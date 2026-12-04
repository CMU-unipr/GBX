// RNA-seq samples: BAM files, conditions, counts and normalisation.

import { call, isDesktop } from './api';
import { app, notify } from './store.svelte';

export type Library = 'unstranded' | 'forward' | 'reverse';
export type Unit = 'raw' | 'cpm' | 'rpkm' | 'tpm';

export interface AssignStats {
  assigned: number;
  noFeature: number;
  ambiguous: number;
}

export interface ScanResult {
  recordsRead: number;
  unmapped: number;
  secondaryOrSupplementary: number;
  multimapping: number;
  lowMapq: number;
  onUnknownSequence: number;
  fragments: number;
  paired: boolean;
  stats: [AssignStats, AssignStats, AssignStats];
  senseFraction: number;
  inferredLibrary: Library;
  byKind: [string, number][];
}

export interface SampleInfo {
  id: number;
  genomeId: number;
  name: string;
  path: string;
  matchedRecords: number;
  unmatchedReferences: string[];
  status: 'running' | 'done' | 'failed';
  progress: number;
  error: string | null;
  settings: { minMapq: number; countMultimapping: boolean };
  result: ScanResult | null;
}

export interface Sample extends SampleInfo {
  condition: string;
}

export interface CountsData {
  key: string;
  features: { id: number; record: number; label: string; name: string; kind: string; product: string; length: number; start: number; end: number; strand: number }[];
  samples: { id: number; name: string; library: Library; fragments: number; stats: AssignStats }[];
  counts: number[][];
  /** feature id -> row */
  row: Map<number, number>;
}

/** Colours for conditions, distinct from the feature palette. */
export const CONDITION_COLORS = ['#0E7C7B', '#D9822B', '#7C5CC4', '#C2417A', '#5E8C31', '#3A6EA5', '#A0522D', '#2B8CBE'];

export const rna = $state({
  samples: [] as Sample[],
  /** 'auto' uses the type detected from the reads */
  library: 'auto' as 'auto' | Library,
  normalize: true,
  /** coverage scale: linear clipped at the 98th percentile, or log */
  scale: 'linear' as 'linear' | 'log',
  unit: 'cpm' as Unit,
  minMapq: 0,
  countMultimapping: false,
  /** sample whose reads are drawn */
  expanded: null as number | null,
  counts: null as CountsData | null,
  /** bumps when coverage must be re-fetched */
  version: 0,
});

/** Condition from a sample name: "ctrl_1", "ctrl-rep2", "ctrlR3" → "ctrl". */
export function guessCondition(name: string): string {
  const m = name.match(/^(.*?)[_\-. ]?(rep|r|replicate)?\d+$/i);
  const c = (m && m[1]) || name;
  return c || name;
}

export function conditions(): string[] {
  const out: string[] = [];
  for (const s of rna.samples) if (!out.includes(s.condition)) out.push(s.condition);
  return out;
}

export function conditionColor(cond: string): string {
  const i = conditions().indexOf(cond);
  return CONDITION_COLORS[(i < 0 ? 0 : i) % CONDITION_COLORS.length];
}

/** Library type actually used for a sample. */
export function libraryOf(s: Sample): Library {
  if (rna.library !== 'auto') return rna.library;
  return s.result?.inferredLibrary ?? 'unstranded';
}

export function libIndex(l: Library): number {
  return l === 'unstranded' ? 0 : l === 'forward' ? 1 : 2;
}

let polling: ReturnType<typeof setInterval> | undefined;

export async function refreshSamples() {
  const g = app.genome;
  if (!g) return;
  const list = await call<SampleInfo[]>('list_samples', { genomeId: g.id });
  const prev = new Map(rna.samples.map((s) => [s.id, s]));
  let finished = false;
  rna.samples = list.map((s) => {
    const p = prev.get(s.id);
    if (p && p.status !== 'done' && s.status === 'done') finished = true;
    if (p && p.status !== 'failed' && s.status === 'failed') notify(`${s.name}: ${s.error}`, 'error', 9000);
    return { ...s, name: p?.name ?? s.name, condition: p?.condition ?? guessCondition(s.name) };
  });
  const doneKey = rna.samples.filter((s) => s.status === 'done').map((s) => s.id).join(',');
  if (finished || (doneKey && (!rna.counts || !rna.counts.key.endsWith(`:${doneKey}`)))) {
    rna.version++;
    loadCounts();
  }
  const running = rna.samples.some((s) => s.status === 'running');
  if (running && !polling) polling = setInterval(refreshSamples, 300);
  if (!running && polling) {
    clearInterval(polling);
    polling = undefined;
  }
}

export async function addBams(paths: string[]) {
  const g = app.genome;
  if (!g) return;
  for (const path of paths) {
    try {
      const s = await call<SampleInfo>('add_bam', {
        genomeId: g.id,
        path,
        minMapq: rna.minMapq,
        countMultimapping: rna.countMultimapping,
      });
      if (s.unmatchedReferences.length) {
        notify(`${s.name}: ${s.unmatchedReferences.length} sequenze del BAM non corrispondono al genoma (${s.unmatchedReferences.slice(0, 3).join(', ')})`, 'info', 8000);
      }
    } catch (e) {
      notify(`${path.split(/[\\/]/).pop()}: ${e instanceof Error ? e.message : e}`, 'error', 10000);
    }
  }
  await refreshSamples();
}

/** Desktop: choose BAM files with the system dialog. */
export async function chooseBams() {
  if (!isDesktop) return false;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const sel = await open({ multiple: true, filters: [{ name: 'BAM', extensions: ['bam'] }] });
  if (!sel) return true;
  await addBams(Array.isArray(sel) ? sel : [sel]);
  return true;
}

export async function removeSample(id: number) {
  await call('remove_sample', { sampleId: id });
  rna.samples = rna.samples.filter((s) => s.id !== id);
  if (rna.expanded === id) rna.expanded = null;
  rna.version++;
  loadCounts();
}

export async function rescan() {
  const g = app.genome;
  if (!g || !rna.samples.length) return;
  await call('rescan_samples', { genomeId: g.id, minMapq: rna.minMapq, countMultimapping: rna.countMultimapping });
  rna.counts = null;
  await refreshSamples();
}

export function resetSamples() {
  rna.samples = [];
  rna.counts = null;
  rna.expanded = null;
  rna.version++;
}

export async function loadCounts() {
  const g = app.genome;
  const done = rna.samples.filter((s) => s.status === 'done');
  if (!g || !done.length) {
    rna.counts = null;
    return;
  }
  const lib = rna.library;
  const key = `${g.id}:${lib}:${done.map((s) => s.id).join(',')}`;
  const c = await call<Omit<CountsData, 'key' | 'row'>>('get_counts', {
    genomeId: g.id,
    sampleIds: done.map((s) => s.id),
    library: lib,
  });
  const row = new Map<number, number>();
  c.features.forEach((f, i) => row.set(f.id, i));
  rna.counts = { ...c, key, row };
}

/** Normalised values of one sample column. */
export function normalized(col: number[], lengths: number[], unit: Unit): number[] {
  if (unit === 'raw') return col;
  const total = col.reduce((a, b) => a + b, 0) || 1;
  if (unit === 'cpm') return col.map((c) => (c * 1e6) / total);
  if (unit === 'rpkm') return col.map((c, i) => (c * 1e9) / (total * Math.max(1, lengths[i])));
  const rates = col.map((c, i) => c / Math.max(1, lengths[i]));
  const rs = rates.reduce((a, b) => a + b, 0) || 1;
  return rates.map((r) => (r * 1e6) / rs);
}

export const UNIT_LABEL: Record<Unit, string> = { raw: 'Conteggi grezzi', cpm: 'CPM', rpkm: 'RPKM', tpm: 'TPM' };
