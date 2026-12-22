// Primer design shared by the gene panel, the list of genes, the check of
// existing primers and the PDF reports.
import { copyText } from './api';
import { app, notify } from './store.svelte';

export interface Structure { dg: number; tm: number | null; pairs: number; end3: boolean; drawing: string[] }
export interface Site { record: number; start: number; strand: number; mismatches: number; mismatches3: number }
export interface Primer {
  seq: string; start: number; end: number; strand: number; tm: number; gc: number;
  hairpin: Structure; selfDimer: Structure; sites: number; notes: string[];
}
export interface Product {
  record: number; start: number; end: number; size: number; ends: [string, string]; mismatches: [number, number]; gene: string; intended: boolean;
}
export interface Pair {
  left: Primer; right: Primer; probe: Primer | null; product: number; productTm: number; productGc: number; dimer: Structure;
  annealing: number; annealingOpt: number; amplicons: number; products: Product[]; penalty: number; warnings: string[]; amplicon: string;
}
export interface Check { primers: Primer[]; sites: Site[][]; dimer: Structure | null; products: Product[]; annealing: number; tmDiff: number }

/** Criteria, shared by all the primer windows. */
export const crit = $state({
  mode: 'qpcr' as 'qpcr' | 'probe' | 'pcr' | 'whole',
  productMin: 70,
  productMax: 200,
  optTm: 60,
  tmRange: 2,
  minLen: 18,
  maxLen: 25,
  minGc: 40,
  maxGc: 60,
  flank: 150,
  clamp: true,
  naMm: 50,
  mgMm: 1.5,
  dntpMm: 0.6,
  oligoNm: 50,
});

export const MODES: { id: typeof crit.mode; label: string; hint: string }[] = [
  { id: 'qpcr', label: 'qPCR (SYBR)', hint: 'Short product inside the gene' },
  { id: 'probe', label: 'qPCR with probe (TaqMan)', hint: 'Short product with a hydrolysis probe between the primers, Tm 7–11 °C higher' },
  { id: 'pcr', label: 'PCR inside the gene', hint: 'Longer product, for a band on a gel or for sequencing' },
  { id: 'whole', label: 'PCR of the whole gene', hint: 'Primers outside the gene: the product contains all of it' },
];

export function setMode(m: typeof crit.mode) {
  crit.mode = m;
  if (m === 'pcr') [crit.productMin, crit.productMax] = [300, 1000];
  else if (m !== 'whole') [crit.productMin, crit.productMax] = [70, m === 'probe' ? 160 : 200];
}

export function primerSettings(results = 5) {
  const c = crit;
  return {
    results,
    productMin: c.productMin, productMax: c.productMax,
    optTm: c.optTm, minTm: c.optTm - c.tmRange, maxTm: c.optTm + c.tmRange,
    minLen: c.minLen, maxLen: c.maxLen, minGc: c.minGc, maxGc: c.maxGc, gcClamp: c.clamp,
    flank: c.mode === 'whole' ? Math.max(30, c.flank) : 0, probe: c.mode === 'probe',
    naMm: c.naMm, mgMm: c.mgMm, dntpMm: c.dntpMm, oligoNm: c.oligoNm,
  };
}

/** last designs, by target (feature or region of a genome) */
export const designs = $state({ byTarget: {} as Record<string, { record: number; pairs: Pair[] }> });
/** the window that checks existing primers */
export const checker = $state({ open: false, forward: '', reverse: '' });

export const recordName = (i: number) => app.genome?.records[i]?.name ?? '';
export const place = (p: { record: number; start: number; end: number }) => `${recordName(p.record)}:${(p.start + 1).toLocaleString('en-US')}–${p.end.toLocaleString('en-US')}`;
export const isSpecific = (p: Pair) => p.amplicons === 1;

export function orderLines(label: string, p: Pair, suffix = ''): string[] {
  return [`${label}_F${suffix}\t${p.left.seq}`, `${label}_R${suffix}\t${p.right.seq}`, ...(p.probe ? [`${label}_P${suffix}\t${p.probe.seq}`] : [])];
}

export async function copyOrder(lines: string[]) {
  try {
    await copyText(lines.join('\n') + '\n');
    notify(`${lines.length} oligos copied (name and sequence, ready for an order form)`);
  } catch {
    notify('Cannot access the clipboard', 'error');
  }
}

export const dgText = (s: Structure) => (s.tm === null ? 'none' : `ΔG ${s.dg.toFixed(1)} · Tm ${s.tm < 0 ? '< 0' : Math.round(s.tm)} °C`);
