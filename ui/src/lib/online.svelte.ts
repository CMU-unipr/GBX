// Searches on public servers, only when the user asks: NCBI BLAST (opens the
// browser) and protein domains from InterPro (Pfam and the member databases).
import { call, copyText, saveXlsx } from './api';
import { md5 } from './md5';
import { app, notify } from './store.svelte';
import { openLink } from './update.svelte';
import type { FeatureDetail } from './types';

export type Program = 'blastp' | 'tblastn' | 'blastn' | 'blastx';
export const PROGRAMS: { id: Program; uses: 'protein' | 'dna'; label: string }[] = [
  { id: 'blastp', uses: 'protein', label: 'protein against proteins' },
  { id: 'tblastn', uses: 'protein', label: 'protein against translated DNA' },
  { id: 'blastn', uses: 'dna', label: 'DNA against DNA' },
  { id: 'blastx', uses: 'dna', label: 'translated DNA against proteins' },
];

export function blastUrl(program: Program, name: string, seq: string): string {
  const q = seq ? `&QUERY=${encodeURIComponent(`>${name.replace(/[^\w.\- ]+/g, '_')}\n${seq}`)}` : '';
  return `https://blast.ncbi.nlm.nih.gov/Blast.cgi?PROGRAM=${program}&PAGE_TYPE=BlastSearch&LINK_LOC=blasthome${q}`;
}

/** Open NCBI BLAST in the browser with the sequence already in the form. */
export async function openBlast(program: Program, name: string, seq: string) {
  const url = blastUrl(program, name, seq);
  // long addresses are cut by some browsers and servers: paste instead
  if (url.length <= 7000) return openLink(url);
  try {
    await copyText(`>${name}\n${seq}\n`);
    notify('The sequence is long, so it was copied: paste it in the first box of the BLAST page', 'info', 9000);
  } catch {
    notify('Copy the sequence from the panel and paste it in the BLAST page', 'error');
  }
  await openLink(blastUrl(program, name, ''));
}

export interface Domain {
  accession: string; name: string; database: string; type: string;
  interpro: string | null; interproName: string | null;
  start: number; end: number; evalue: number | null;
}
export interface DomainResult { status: 'busy' | 'done' | 'unknown' | 'error'; message: string; domains: Domain[]; length: number; source: string }

/** results by protein fingerprint, for this session */
export const domains = $state({ by: {} as Record<string, DomainResult> });
export const cleanProtein = (p: string) => p.replace(/\*+$/, '').toUpperCase();
export const domainKey = (p: string) => md5(cleanProtein(p));

type Match = {
  signature?: { accession?: string; name?: string | null; description?: string | null; type?: string | null; signatureLibraryRelease?: { library?: string }; entry?: { accession?: string; name?: string; description?: string; type?: string } | null };
  source?: string; evalue?: number;
  locations?: { start: number; end: number; evalue?: number }[];
};
export function parseMatches(matches: Match[]): Domain[] {
  const out: Domain[] = [];
  for (const m of matches ?? []) {
    const s = m.signature;
    // InterPro-N repeats the entries as predictions of a neural network: only the curated models are listed
    if (!s?.accession || m.source === 'InterPro-N') continue;
    for (const l of m.locations ?? [])
      out.push({
        accession: s.accession,
        name: s.description || s.name || s.entry?.description || s.accession,
        database: s.signatureLibraryRelease?.library ?? m.source ?? '',
        type: s.entry?.type ?? s.type ?? '',
        interpro: s.entry?.accession ?? null,
        interproName: s.entry?.description ?? s.entry?.name ?? null,
        start: l.start, end: l.end,
        evalue: l.evalue ?? m.evalue ?? null,
      });
  }
  const rank = (d: Domain) => (/^pfam$/i.test(d.database) ? 0 : 1);
  return out.sort((a, b) => rank(a) - rank(b) || a.database.localeCompare(b.database) || a.start - b.start);
}

/** Known proteins: InterPro answers from the fingerprint of the sequence alone. */
export async function lookupDomains(protein: string) {
  const p = cleanProtein(protein), key = md5(p);
  if (domains.by[key]?.status === 'done' || domains.by[key]?.status === 'busy') return;
  const set = (r: Partial<DomainResult>) => (domains.by[key] = { status: 'busy', message: '', domains: [], length: p.length, source: 'InterPro', ...r });
  set({ message: 'Asking InterPro…' });
  try {
    const r = await fetch(`https://www.ebi.ac.uk/interpro/matches/api/matches/${key}`, { signal: AbortSignal.timeout(30_000) });
    if (r.status === 404) return void set({ status: 'unknown', message: 'InterPro has no stored result for this exact protein.' });
    if (!r.ok) throw new Error(`the server answered ${r.status}`);
    const j = (await r.json()) as { matches?: Match[] };
    set({ status: 'done', domains: parseMatches(j.matches ?? []), source: 'InterPro, stored result for the identical sequence' });
  } catch (e) {
    set({ status: 'error', message: `InterPro cannot be reached (${e instanceof Error ? e.message : e}). Check the internet connection.` });
  }
}

const REST = 'https://www.ebi.ac.uk/Tools/services/rest/iprscan5';
const EMAIL = 'gbx.interpro.email';
export const savedEmail = () => { try { return localStorage.getItem(EMAIL) ?? ''; } catch { return ''; } };

/** New proteins: a full InterProScan job at EMBL-EBI (sends the sequence and an e-mail address). */
export async function scanDomains(protein: string, email: string, title: string) {
  const p = cleanProtein(protein), key = md5(p);
  const set = (r: Partial<DomainResult>) => (domains.by[key] = { status: 'busy', message: '', domains: [], length: p.length, source: 'InterProScan at EMBL-EBI', ...r });
  if (!/^\S+@\S+\.\S+$/.test(email)) return void set({ status: 'unknown', message: 'Write a valid e-mail address: EMBL-EBI asks for it with every job.' });
  if (/[^A-Z]/.test(p)) return void set({ status: 'error', message: 'This translation has internal stop codons or unusual symbols and cannot be scanned.' });
  try { localStorage.setItem(EMAIL, email); } catch { /* storage unavailable */ }
  set({ message: 'Sending the protein to InterProScan…' });
  try {
    const run = await fetch(`${REST}/run`, { method: 'POST', body: new URLSearchParams({ email, title: title.slice(0, 60), sequence: p, stype: 'p' }) });
    const id = await run.text();
    if (!run.ok) throw new Error(/<description>([^<]*)/.exec(id)?.[1] ?? `the server answered ${run.status}`);
    const t0 = Date.now();
    for (;;) {
      await new Promise((r) => setTimeout(r, 10_000));
      const s = (await (await fetch(`${REST}/status/${id}`)).text()).trim();
      if (s === 'FINISHED') break;
      if (s !== 'RUNNING' && s !== 'QUEUED' && s !== 'PENDING') throw new Error(`the job ended with ${s}`);
      const min = Math.floor((Date.now() - t0) / 60_000);
      if (min >= 40) throw new Error('the job takes too long: try again later');
      set({ message: `InterProScan is running${min ? ` (${min} min)` : ''}: usually a few minutes. You can keep working.` });
    }
    const j = (await (await fetch(`${REST}/result/${id}/json`)).json()) as { results?: { matches?: Match[] }[] };
    set({ status: 'done', domains: parseMatches(j.results?.[0]?.matches ?? []) });
  } catch (e) {
    set({ status: 'error', message: `InterProScan: ${e instanceof Error ? e.message : e}` });
  }
}

/** Page of a signature or InterPro entry. */
export function domainUrl(d: Domain): string {
  const base = 'https://www.ebi.ac.uk/interpro';
  if (/^pfam$/i.test(d.database)) return `${base}/entry/pfam/${d.accession}/`;
  return d.interpro ? `${base}/entry/InterPro/${d.interpro}/` : `${base}/search/text/${encodeURIComponent(d.accession)}/`;
}

export const seqName = (d: FeatureDetail) => {
  const tag = d.qualifiers.find(([k]) => k === 'locus_tag')?.[1] ?? d.feature.name;
  return tag === d.feature.name ? tag : `${tag} ${d.feature.name}`;
};

// ---------- domains of many genes at once ----------

export const domainBatch = $state({ running: false, done: 0, total: 0, stop: false });
const BATCH_MAX = 300;

/** Stored InterPro results for the proteins of the chosen genes, saved as one Excel file.
 *  Only the fingerprint (MD5) of each protein is sent, never the sequence. */
export async function batchDomains(ids: number[]) {
  const g = app.genome;
  if (!g || domainBatch.running || !ids.length) return;
  const list = ids.slice(0, BATCH_MAX);
  Object.assign(domainBatch, { running: true, done: 0, total: list.length, stop: false });
  const perDomain: (string | number | null)[][] = [], perGene: (string | number | null)[][] = [];
  try {
    for (const id of list) {
      if (domainBatch.stop || app.genome?.id !== g.id) break;
      const d = await call<FeatureDetail>('get_feature', { genomeId: g.id, featureId: id }).catch(() => null);
      domainBatch.done++;
      if (!d) continue;
      const q = (k: string) => d.qualifiers.find(([n]) => n === k)?.[1] ?? '';
      const tag = q('locus_tag') || d.feature.name, gene = q('gene'), product = q('product');
      if (!d.protein) { perGene.push([tag, gene, product, null, 'not a protein-coding gene', '']); continue; }
      const p = cleanProtein(d.protein), key = md5(p);
      await lookupDomains(p);
      const r = domains.by[key];
      const found = r?.status === 'done' ? r.domains : [];
      perGene.push([tag, gene, product, p.length, r?.status === 'done' ? (found.length ? `${found.length} matches` : 'no domain found') : r?.status === 'unknown' ? 'not in InterPro (new protein: use the full scan from the gene panel)' : 'InterPro not reachable', [...new Set(found.map((x) => x.interproName || x.name).filter(Boolean))].join('; ')]);
      for (const x of found) perDomain.push([tag, gene, product, p.length, x.database, x.accession, x.name, x.type, x.interpro ?? '', x.interproName ?? '', x.start, x.end, x.evalue]);
      // a short pause between requests, not to load the public server
      await new Promise((ok) => setTimeout(ok, 120));
    }
    if (!perGene.length) return;
    const base = (g.name ?? 'genome').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
    const ok = await saveXlsx(`${base}_domains_${perGene.length}_genes.xlsx`, 'Per gene', ['Locus tag', 'Gene', 'Product', 'Protein length (aa)', 'Result', 'Domains and families'], perGene, [
      ['All matches', ['Locus tag', 'Gene', 'Product', 'Protein length (aa)', 'Database', 'Accession', 'Name', 'Type', 'InterPro entry', 'InterPro name', 'From (aa)', 'To (aa)', 'E-value'], perDomain],
      ['Read me', ['Note'], [['Stored InterPro results for proteins identical to yours (looked up by MD5 fingerprint; the sequences were not sent).'], ['Source: InterPro, EMBL-EBI (https://www.ebi.ac.uk/interpro/). Cite InterPro when you publish these results.'], [`Looked up on ${new Date().toISOString().slice(0, 10)} with GBX.`], ['Proteins not in InterPro are new: run the full scan from the panel of the gene.']]],
    ]);
    if (ok) notify(`Domains of ${perGene.length} genes saved${ids.length > BATCH_MAX ? ` (the first ${BATCH_MAX} of ${ids.length})` : ''}`);
  } finally {
    domainBatch.running = false;
  }
}
