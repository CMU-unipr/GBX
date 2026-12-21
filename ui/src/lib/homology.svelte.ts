// Similarity search (BLAST-like, computed by GBX on this computer): genes or
// pasted sequences against the open genomes. Results stay here while the user
// moves around, switches tab or genome.
import { call, saveText, saveXlsx } from './api';
import { app, focusFeature, notify, recordPlace, selectRegion, showRecord } from './store.svelte';
import { num } from './format';

export interface SimHit {
  genomeId: number;
  genome: string;
  record: number;
  recordName: string;
  featureId: number | null;
  locusTag: string;
  gene: string;
  product: string;
  kind: string;
  start: number;
  end: number;
  strand: number;
  self: boolean;
  identity: number;
  positives: number;
  alnLen: number;
  gaps: number;
  qStart: number;
  qEnd: number;
  sStart: number;
  sEnd: number;
  subjectLen: number;
  qCov: number;
  sCov: number | null;
  evalue: number;
  bits: number;
  alignment: { query: string; mid: string; subject: string };
}
export interface SimQuery {
  label: string;
  description: string;
  length: number;
  molecule: 'protein' | 'dna';
  sourceGenome: number | null;
  sourceFeature: number | null;
  hits: SimHit[];
}

export const sim = $state({
  /** genes of `sourceGenome` used as queries */
  ids: [] as number[],
  sourceGenome: null as number | null,
  sourceLabel: '',
  /** pasted sequences (FASTA or plain) */
  fasta: '',
  molecule: 'protein' as 'protein' | 'dna',
  /** genomes to search; empty = all open genomes */
  targets: [] as number[],
  evalue: 1e-5,
  maxHits: 50,
  hideSelf: true,
  minIdentity: 0,
  minCoverage: 0,
  busy: false,
  error: '',
  result: null as SimQuery[] | null,
  seconds: 0,
  /** incremented to ask the app to show the panel */
  request: 0,
});

/** Use these genes as queries and show the panel (the search starts at once). */
export function searchSimilar(ids: number[], molecule: 'protein' | 'dna' = 'protein', label = '') {
  const g = app.genome;
  if (!g || !ids.length) return;
  sim.ids = [...ids];
  sim.sourceGenome = g.id;
  sim.sourceLabel = label;
  sim.fasta = '';
  sim.molecule = molecule;
  sim.request++;
  void runSearch();
}

let token = 0;
export async function runSearch() {
  if (!sim.ids.length && !sim.fasta.trim()) {
    sim.error = 'Choose genes (tick them in the gene list, then right-click → Find similar sequences) or paste a sequence.';
    return;
  }
  const t = ++token;
  sim.busy = true;
  sim.error = '';
  const t0 = performance.now();
  try {
    const r = await call<{ queries: SimQuery[] }>('homology_search', {
      genomeId: sim.ids.length ? sim.sourceGenome : null,
      ids: sim.ids,
      fasta: sim.fasta,
      molecule: sim.ids.length ? sim.molecule : sim.molecule === 'dna' ? 'dna' : 'auto',
      targets: sim.targets,
      evalue: sim.evalue,
      maxHits: sim.maxHits,
    });
    if (t !== token) return;
    sim.result = r.queries;
    sim.seconds = (performance.now() - t0) / 1000;
  } catch (e) {
    if (t === token) sim.error = String(e instanceof Error ? e.message : e);
  } finally {
    if (t === token) sim.busy = false;
  }
}

/** Hits passing the filters of the panel. */
export function shownHits(q: SimQuery): SimHit[] {
  return q.hits.filter((h) => !(sim.hideSelf && h.self) && h.identity >= sim.minIdentity && h.qCov >= sim.minCoverage);
}

/** set by the app: switch to another open genome */
export const simHooks: { switchGenome: null | ((id: number) => void) } = { switchGenome: null };

/** Show a hit in the genome view (switching genome when needed). */
export function goToHit(h: SimHit) {
  if (app.genome?.id !== h.genomeId) simHooks.switchGenome?.(h.genomeId);
  if (app.genome?.id !== h.genomeId) return;
  if (h.featureId !== null && h.kind) {
    focusFeature({ id: h.featureId, record: h.record, start: h.start, end: h.end, strand: h.strand });
  } else {
    const pad = Math.max(200, (h.end - h.start) * 0.5);
    showRecord(h.record, Math.max(0, h.start - pad), h.end + pad);
    selectRegion(h.start, h.end, { strand: h.strand });
  }
  recordPlace();
}

export const fmtE = (e: number) => (e === 0 ? '0' : e < 1e-3 ? e.toExponential(0).replace('e', 'e') : e < 0.1 ? e.toFixed(3) : e.toFixed(2));

/** Excel table of all shown hits. */
export async function saveHitsXlsx() {
  if (!sim.result) return;
  const headers = ['Query', 'Query description', 'Query length', 'Genome', 'Contig', 'Hit locus tag', 'Hit gene', 'Hit product', 'Identity %', 'Positives %', 'Alignment length', 'Gaps', 'Query start', 'Query end', 'Query coverage %', 'Hit start', 'Hit end', 'Hit coverage %', 'Strand', 'E-value', 'Bit score'];
  const rows: (string | number | null)[][] = [];
  for (const q of sim.result) {
    for (const h of shownHits(q)) {
      rows.push([q.label, q.description, q.length, h.genome, h.recordName, h.locusTag, h.gene, h.product, +h.identity.toFixed(1), +h.positives.toFixed(1), h.alnLen, h.gaps, h.qStart, h.qEnd, +h.qCov.toFixed(1), q.molecule === 'dna' ? h.start + 1 : h.sStart, q.molecule === 'dna' ? h.end : h.sEnd, h.sCov === null ? null : +h.sCov.toFixed(1), h.strand < 0 ? '-' : '+', h.evalue, +h.bits.toFixed(1)]);
    }
  }
  if (await saveXlsx(`similar_sequences_${sim.result.length}_queries.xlsx`, 'Similar sequences', headers, rows)) notify(`Saved ${num(rows.length)} hits (Excel)`);
}

/** Multi-FASTA of the genes hit (proteins or DNA, as the search), from every genome. */
export async function saveHitsFasta() {
  if (!sim.result) return;
  const byGenome = new Map<number, Set<number>>();
  let regions = 0;
  for (const q of sim.result) {
    for (const h of shownHits(q)) {
      if (h.featureId === null) {
        regions++;
        continue;
      }
      if (!byGenome.has(h.genomeId)) byGenome.set(h.genomeId, new Set());
      byGenome.get(h.genomeId)!.add(h.featureId);
    }
  }
  const molecule = sim.result.some((q) => q.molecule === 'protein') ? 'protein' : 'dna';
  let text = '';
  let n = 0;
  for (const [gid, ids] of byGenome) {
    const r = await call<{ fasta: string; count: number }>('features_fasta', { genomeId: gid, ids: [...ids], molecule });
    text += r.fasta;
    n += r.count;
  }
  if (!n) {
    notify('No gene among the hits to save.', 'error');
    return;
  }
  if (await saveText(`similar_sequences_${n}_${molecule === 'protein' ? 'proteins.faa' : 'genes.fna'}`, text, molecule === 'protein' ? 'faa' : 'fna', molecule === 'protein' ? 'Protein FASTA' : 'Nucleotide FASTA')) {
    notify(`Saved ${num(n)} hit ${molecule === 'protein' ? 'proteins' : 'genes'} as multi-FASTA${regions ? ` (${regions} hits outside genes not included)` : ''}`);
  }
}
