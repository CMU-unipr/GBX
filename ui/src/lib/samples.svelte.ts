// RNA-seq samples: BAM files, conditions, counts and normalisation.

import { call, isDesktop } from './api';
import { app, notify } from './store.svelte';
import { medianRatioFactors, tmmFactors } from './normalize';

export type Library = 'unstranded' | 'forward' | 'reverse';
export type Unit = 'raw' | 'cpm' | 'rpkm' | 'tpm' | 'norm' | 'tmm';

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

export interface ReferenceAudit {
  reference: string;
  length: number;
  contig: string | null;
  contigLength: number | null;
  status: 'exact' | 'unversioned' | 'unmatched' | 'ambiguous' | 'length_mismatch' | 'duplicate_mapping';
}

export interface SampleInfo {
  id: number;
  genomeId: number;
  name: string;
  path: string;
  matchedRecords: number;
  unmatchedReferences: string[];
  referenceAudit?: ReferenceAudit[];
  status: 'running' | 'done' | 'failed';
  progress: number;
  error: string | null;
  settings: { minMapq: number; countMultimapping: boolean };
  result: ScanResult | null;
}

export interface Sample extends SampleInfo {
  condition: string;
  /** batch, donor or pair; used only when `rna.useBatch` is on */
  batch: string;
}

export interface CountsData {
  key: string;
  features: { id: number; record: number; label: string; name: string; kind: string; product: string; length: number; start: number; end: number; strand: number;
    /** other features of the same gene (a second protein from another start codon), counted together with it */
    also?: number[] }[];
  samples: { id: number; name: string; library: Library; fragments: number; stats: AssignStats }[];
  counts: number[][];
  /** reads on the opposite strand of each gene (stranded libraries), per sample */
  antisense: (number[] | null)[];
  /** feature id -> row */
  row: Map<number, number>;
}

/** Colours for conditions, distinct from the feature palette. */
export const CONDITION_COLORS = ['#0E7C7B', '#D9822B', '#7C5CC4', '#C2417A', '#5E8C31', '#3A6EA5', '#A0522D', '#2B8CBE'];

export const rna = $state({
  /** BAM files that could not be added, with a plain explanation (shown in the Samples panel) */
  addErrors: [] as { file: string; message: string; detail: string }[],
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
  countRevision: 0,
  /** bumps when coverage must be re-fetched */
  version: 0,
  /** one coverage track per condition (mean of replicates) instead of one per sample */
  groupTracks: false,
  /** RNA-seq coverage tracks folded to one header row in the genome view */
  covCollapsed: false,
  /** samples whose coverage track is hidden */
  hiddenSamples: [] as number[],
  /** mark unannotated transcripts in the view */
  showNovel: true,
  /** unannotated transcripts */
  novel: null as NovelData | null,
  novelBusy: false,
  /** differential expression */
  de: null as DeData | null,
  deBusy: false,
  deError: null as { key: string; message: string } | null,
  /** test used: built-in DESeq2-like method or real DESeq2 through R */
  deMethod: 'builtin' as 'builtin' | 'deseq2',
  rStatus: null as null | { rscript: string | null; rVersion: string | null; deseq2: string | null; apeglm: boolean; message: string },
  /** condition compared (B) against the reference (A) */
  deB: '',
  deA: '',
  fdr: 0.05,
  /** test |log2FC| above this value (0 = any difference) */
  lfcThreshold: 0,
  /** 'pair': B against A; 'any': any difference among all the conditions */
  deTest: 'pair' as 'pair' | 'any',
  /** account for batches, donors or pairs */
  useBatch: false,
  /** results of all the pairwise comparisons */
  all: null as AllComparisons | null,
  allBusy: 0,
});

export interface AllComparisons {
  key: string;
  conditions: string[];
  items: DeData[];
}

export interface NovelRegion {
  record: number;
  start: number;
  end: number;
  strand: number;
  class: 'intergenic' | 'antisense' | '5utr' | '3utr' | 'between';
  depth: number;
  peak: number;
  byCondition: number[];
  opposite: string | null;
  left: [string, number] | null;
  right: [string, number] | null;
  adjacent: string | null;
  longestOrf: number;
  overlaps: string[];
}

export interface NovelData {
  key: string;
  conditions: string[];
  regions: NovelRegion[];
  threshold: number;
  autoThreshold: boolean;
  background: number;
  stranded: boolean;
  totalFound: number;
  minLen: number;
}

/** Find transcribed regions outside the annotation, on all finished samples. */
export async function runNovel(minDepth: number | null, minLen: number): Promise<void> {
  const g = app.genome;
  const done = rna.samples.filter((s) => s.status === 'done');
  if (!g || !done.length) return;
  const conds = conditions().filter((c) => done.some((s) => s.condition === c));
  const key = `${g.id}:${app.version}:${rna.library}:${done.map((s) => s.id + s.condition).join(',')}:${minDepth}:${minLen}:${app.settings.geneticCode}`;
  if (rna.novel?.key === key) return;
  rna.novelBusy = true;
  try {
    const r = await call<Omit<NovelData, 'key' | 'conditions' | 'minLen'>>('find_transcripts', {
      genomeId: g.id,
      sampleIds: done.map((s) => s.id),
      groups: done.map((s) => conds.indexOf(s.condition)),
      conditions: conds.length,
      library: rna.library,
      minDepth,
      minLen,
      geneticCode: app.settings.geneticCode,
    });
    rna.novel = { ...r, key, conditions: conds, minLen };
  } catch (e) {
    notify(`Unannotated transcripts: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    rna.novelBusy = false;
  }
}

export interface DeGene {
  baseMean: number;
  meanA: number;
  meanB: number;
  log2fc: number;
  lfcSe: number | null;
  stat: number | null;
  pvalue: number | null;
  padj: number | null;
  dispersion: number | null;
  /** DESeq2 shrunken log2 fold change (apeglm or normal prior), when run through R */
  shrunkLfc?: number | null;
  dispGene?: number | null;
  dispTrend?: number | null;
  /** one sample drives the result: no p-value */
  outlier?: boolean;
}

export interface DeData {
  key: string;
  a: string;
  b: string;
  nA: number;
  nB: number;
  tested: boolean;
  note: string;
  method: string;
  filterThreshold: number;
  outliers: number;
  residualDf: number;
  /** 'pair' or 'any' (all the conditions) */
  test: 'pair' | 'any';
  fdr: number;
  lfcThreshold: number;
  batch: boolean;
  /** names of the conditions that also helped to estimate the variability */
  others: string[];
  sizeFactors: { sampleId: number; name: string; condition: string; factor: number }[];
  featureIds: number[];
  genes: DeGene[];
  /** feature id -> row */
  row: Map<number, number>;
}

function deInputs(a = rna.deA, b = rna.deB, test: 'pair' | 'any' = rna.deTest) {
  const { fdr, deMethod: method, library, useBatch } = rna;
  const lfcThreshold = test === 'any' ? 0 : rna.lfcThreshold;
  const genomeId = app.genome?.id;
  if (genomeId === undefined || !a || !b || a === b) return null;
  if (rna.samples.some((s) => (s.condition === a || s.condition === b) && s.status !== 'done')) return null;
  // the samples of the other conditions help to estimate the variability of each gene
  const used = rna.samples.filter((s) => s.status === 'done');
  const others = conditions().filter((c) => c !== a && c !== b && used.some((s) => s.condition === c));
  const order = [a, b, ...others];
  const groups = used.map((s) => order.indexOf(s.condition));
  if (!groups.includes(0) || !groups.includes(1)) return null;
  const names = [...new Set(used.map((s) => (s.batch ?? '').trim()))];
  const batches = useBatch ? used.map((s) => names.indexOf((s.batch ?? '').trim())) : [];
  const sampleIds = used.map((s) => s.id);
  const key = JSON.stringify([genomeId, app.version, rna.countRevision, library, sampleIds, groups, a, b, fdr, method, lfcThreshold, test, batches]);
  return { key, a, b, used, others, test, fdr, lfcThreshold, batch: useBatch && names.length > 1, args: { genomeId, sampleIds, groups, batches, library, fdr, method, lfcThreshold, lrt: test === 'any' } };
}

async function requestDe(input: NonNullable<ReturnType<typeof deInputs>>): Promise<DeData> {
  const { key, a, b, used, args } = input;
  const r = await call<{ featureIds: number[]; result: { sizeFactors: number[]; genes: DeGene[]; tested: boolean; filterThreshold: number; note: string; method: string; outliers?: number; residualDf?: number } }>('differential_expression', args);
  const row = new Map<number, number>();
  r.featureIds.forEach((id, i) => row.set(id, i));
  for (const f of rna.counts?.features ?? []) for (const id of f.also ?? []) if (row.has(f.id)) row.set(id, row.get(f.id)!);
  return {
    key,
    a,
    b,
    nA: args.groups.filter((g) => g === 0).length,
    nB: args.groups.filter((g) => g === 1).length,
    tested: r.result.tested,
    note: r.result.note,
    method: r.result.method,
    filterThreshold: r.result.filterThreshold,
    outliers: r.result.outliers ?? 0,
    residualDf: r.result.residualDf ?? 0,
    test: input.test,
    fdr: input.fdr,
    lfcThreshold: input.lfcThreshold,
    batch: input.batch,
    others: input.others,
    sizeFactors: used.map((s, k) => ({ sampleId: s.id, name: s.name, condition: s.condition, factor: r.result.sizeFactors[k] })),
    featureIds: r.featureIds,
    genes: r.result.genes,
    row,
  };
}

/** Every pair of conditions, in the order of the samples (later condition against earlier). */
export function comparisonPairs(): { a: string; b: string }[] {
  const c = conditions().filter((x) => rna.samples.some((s) => s.condition === x && s.status === 'done'));
  return c.flatMap((b, j) => c.slice(0, j).map((a) => ({ a, b })));
}

const allKey = () => JSON.stringify(comparisonPairs().map((p) => deInputs(p.a, p.b, 'pair')?.key ?? ''));

export function currentAll(): AllComparisons | null {
  return rna.all && rna.all.key === allKey() ? rna.all : null;
}

/** Run all the pairwise comparisons, one after the other. */
export async function runAllComparisons(): Promise<void> {
  if (rna.allBusy || currentAll()) return;
  const key = allKey();
  const items: DeData[] = [];
  try {
    for (const p of comparisonPairs()) {
      rna.allBusy = items.length + 1;
      const input = deInputs(p.a, p.b, 'pair');
      if (!input || allKey() !== key) return;
      items.push(await requestDe(input));
    }
    if (allKey() === key) rna.all = { key, conditions: conditions(), items };
  } catch (e) {
    notify(`All comparisons: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    rna.allBusy = 0;
  }
}

/** A result is usable only for the current inputs, including the sample scan. */
export function currentDe(): DeData | null {
  const result = rna.de;
  if (!result || result.key !== deInputs()?.key) return null;
  const labels = new Map(rna.samples.map((sample) => [sample.id, sample.name]));
  if (!result.sizeFactors.some((factor) => labels.has(factor.sampleId) && labels.get(factor.sampleId) !== factor.name)) return result;
  return { ...result, sizeFactors: result.sizeFactors.map((factor) => ({ ...factor, name: labels.get(factor.sampleId) ?? factor.name })) };
}

export function currentDeError(): string | null {
  return rna.deError?.key === deInputs()?.key ? rna.deError?.message ?? null : null;
}

let pendingDeKey = '';
let deRequest = 0;

/** Run the current contrast; discard results from superseded requests. */
export async function runDe(retry = false): Promise<void> {
  const input = deInputs();
  if (!input || input.key === pendingDeKey || currentDe() || (!retry && currentDeError())) return;
  const { key } = input;
  const request = ++deRequest;
  pendingDeKey = key;
  rna.de = null;
  rna.deError = null;
  rna.deBusy = true;
  try {
    const result = await requestDe(input);
    if (request !== deRequest || deInputs()?.key !== key) return;
    rna.de = result;
  } catch (e) {
    if (request === deRequest && deInputs()?.key === key) {
      rna.deError = { key, message: e instanceof Error ? e.message : String(e) };
    }
  } finally {
    if (request === deRequest) {
      pendingDeKey = '';
      rna.deBusy = false;
    }
  }
}

/** Is R with DESeq2 available? Asked once. */
export async function checkR(force = false): Promise<void> {
  if (rna.rStatus && !force) return;
  try {
    rna.rStatus = await call('r_status');
  } catch {
    rna.rStatus = { rscript: null, rVersion: null, deseq2: null, apeglm: false, message: 'Cannot check for R.' };
  }
}

/** Default comparison: the second condition against the first. */
export function defaultComparison() {
  const c = conditions();
  if (c.length < 2) return;
  if (!c.includes(rna.deA)) rna.deA = c[0];
  if (!c.includes(rna.deB) || rna.deB === rna.deA) rna.deB = c.find((x) => x !== rna.deA) ?? c[1];
}

/** log2(normalised count + 1) matrix (samples × genes), size factors by median of ratios. */
export function logNormalized(): { names: string[]; conds: string[]; m: number[][] } | null {
  const c = rna.counts;
  if (!c || c.counts.length < 2) return null;
  const n = c.counts[0].length;
  const sf = medianRatioFactors(c.counts);
  const names = c.samples.map((s) => rna.samples.find((x) => x.id === s.id)?.name ?? s.name);
  const conds = c.samples.map((s) => rna.samples.find((x) => x.id === s.id)?.condition ?? '');
  const m = c.counts.map((col, j) => {
    const out = new Array(n);
    for (let i = 0; i < n; i++) out[i] = Math.log2(col[i] / sf[j] + 1);
    return out;
  });
  return { names, conds, m };
}

/** PCA on the most variable genes. Returns coordinates and explained variance. */
export function pca(top = 500): { names: string[]; conds: string[]; pc1: number[]; pc2: number[]; var1: number; var2: number; genes: number } | null {
  const d = logNormalized();
  if (!d || d.m.length < 3) return null;
  const ns = d.m.length;
  const n = d.m[0].length;
  const vars: [number, number][] = [];
  for (let i = 0; i < n; i++) {
    let mu = 0;
    for (let j = 0; j < ns; j++) mu += d.m[j][i];
    mu /= ns;
    let v = 0;
    for (let j = 0; j < ns; j++) v += (d.m[j][i] - mu) ** 2;
    vars.push([v, i]);
  }
  vars.sort((a, b) => b[0] - a[0]);
  const idx = vars.slice(0, Math.min(top, n)).filter((x) => x[0] > 0).map((x) => x[1]);
  if (idx.length < 2) return null;
  // centred data X (ns × k); Gram matrix G = X Xᵀ (ns × ns)
  const X = d.m.map((row) => idx.map((i) => row[i]));
  for (let k = 0; k < idx.length; k++) {
    let mu = 0;
    for (let j = 0; j < ns; j++) mu += X[j][k];
    mu /= ns;
    for (let j = 0; j < ns; j++) X[j][k] -= mu;
  }
  const G = X.map((a) => X.map((b) => a.reduce((s, v, k) => s + v * b[k], 0)));
  const { values, vectors } = jacobiEigen(G);
  const order = values.map((v, i) => [v, i]).sort((a, b) => b[0] - a[0]).map((x) => x[1]);
  const total = values.reduce((a, b) => a + Math.max(0, b), 0) || 1;
  const [e1, e2] = [order[0], order[1]];
  const s1 = Math.sqrt(Math.max(0, values[e1])), s2 = Math.sqrt(Math.max(0, values[e2]));
  return {
    names: d.names,
    conds: d.conds,
    pc1: vectors.map((row) => row[e1] * s1),
    pc2: vectors.map((row) => row[e2] * s2),
    var1: Math.max(0, values[e1]) / total,
    var2: Math.max(0, values[e2]) / total,
    genes: idx.length,
  };
}

/** Pearson correlation between samples on log2 normalised counts. */
export function correlations(): { names: string[]; conds: string[]; r: number[][] } | null {
  const d = logNormalized();
  if (!d) return null;
  const ns = d.m.length;
  const r = Array.from({ length: ns }, () => new Array(ns).fill(1));
  const stats = d.m.map((v) => {
    const mu = v.reduce((a, b) => a + b, 0) / v.length;
    const sd = Math.sqrt(v.reduce((a, b) => a + (b - mu) ** 2, 0));
    return { mu, sd };
  });
  for (let a = 0; a < ns; a++)
    for (let b = a + 1; b < ns; b++) {
      let s = 0;
      for (let i = 0; i < d.m[a].length; i++) s += (d.m[a][i] - stats[a].mu) * (d.m[b][i] - stats[b].mu);
      // undefined when a sample has no variation (e.g. all counts zero): shown as n/a, never as 0
      r[a][b] = r[b][a] = stats[a].sd > 0 && stats[b].sd > 0 ? s / (stats[a].sd * stats[b].sd) : NaN;
    }
  return { names: d.names, conds: d.conds, r };
}

/** Eigen-decomposition of a small symmetric matrix (cyclic Jacobi). */
function jacobiEigen(A: number[][]): { values: number[]; vectors: number[][] } {
  const n = A.length;
  const a = A.map((r) => [...r]);
  const v: number[][] = Array.from({ length: n }, (_, i) => Array.from({ length: n }, (_, j) => (i === j ? 1 : 0)));
  for (let sweep = 0; sweep < 100; sweep++) {
    let off = 0;
    for (let p = 0; p < n; p++) for (let q = p + 1; q < n; q++) off += a[p][q] ** 2;
    if (off < 1e-18) break;
    for (let p = 0; p < n; p++)
      for (let q = p + 1; q < n; q++) {
        if (Math.abs(a[p][q]) < 1e-300) continue;
        const theta = (a[q][q] - a[p][p]) / (2 * a[p][q]);
        const t = Math.sign(theta || 1) / (Math.abs(theta) + Math.sqrt(theta * theta + 1));
        const c = 1 / Math.sqrt(t * t + 1), s = t * c;
        for (let k = 0; k < n; k++) {
          const akp = a[k][p], akq = a[k][q];
          a[k][p] = c * akp - s * akq;
          a[k][q] = s * akp + c * akq;
        }
        for (let k = 0; k < n; k++) {
          const apk = a[p][k], aqk = a[q][k];
          a[p][k] = c * apk - s * aqk;
          a[q][k] = s * apk + c * aqk;
        }
        for (let k = 0; k < n; k++) {
          const vkp = v[k][p], vkq = v[k][q];
          v[k][p] = c * vkp - s * vkq;
          v[k][q] = s * vkp + c * vkq;
        }
      }
  }
  return { values: a.map((r, i) => r[i]), vectors: v };
}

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
  if (app.genome?.id !== g.id) return;
  const prev = new Map(rna.samples.map((s) => [s.id, s]));
  const previousDone = rna.samples.filter((s) => s.status === 'done').map((s) => s.id).join(',');
  rna.samples = list.map((s) => {
    const p = prev.get(s.id);
    if (p?.status !== 'failed' && s.status === 'failed') notify(`${s.name}: ${s.error}`, 'error', 9000);
    return { ...s, name: p?.name ?? s.name, condition: p?.condition ?? guessCondition(s.name), batch: p?.batch ?? '' };
  });
  const doneKey = rna.samples.filter((s) => s.status === 'done').map((s) => s.id).join(',');
  if (previousDone !== doneKey) {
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
  // show the coverage that is being added (it can be folded again from its header row)
  rna.covCollapsed = false;
  for (const path of paths) {
    try {
      const s = await call<SampleInfo>('add_bam', {
        genomeId: g.id,
        path,
        minMapq: rna.minMapq,
        countMultimapping: rna.countMultimapping,
      });
      if (s.unmatchedReferences.length) {
        notify(`${s.name}: ${s.unmatchedReferences.length} BAM sequences do not match the genome (${s.unmatchedReferences.slice(0, 3).join(', ')})`, 'info', 8000);
      }
    } catch (e) {
      const file = path.split(/[\\/]/).pop() ?? path;
      const detail = e instanceof Error ? e.message : String(e);
      const message = explainBamError(detail);
      rna.addErrors = [...rna.addErrors.filter((x) => x.file !== file), { file, message, detail }];
      notify(`${file} was not added: ${message}`, 'error', 10000);
    }
  }
  await refreshSamples();
}

/** Plain-language reason why a BAM could not be added. */
export function explainBamError(detail: string): string {
  if (/index .* is missing|no index|\.bai/i.test(detail)) return 'its index (.bai or .csi file) is missing next to it. Create it with "samtools index" and add the BAM again.';
  if (/no BAM reference matches/i.test(detail)) return 'it was aligned to a different genome: none of its sequences matches this genome by name and length. Open the genome used for the alignment, or align the reads again to this genome.';
  if (/not look like a valid BAM|not a BAM|BGZF|gzip|buffer/i.test(detail)) return 'it is not a BAM file, or it is damaged or incomplete (for example a download that did not finish).';
  if (/No such file|cannot read|not found/i.test(detail)) return 'the file cannot be found or read (moved, renamed or on a disconnected drive?).';
  if (/already/i.test(detail)) return 'it is already loaded.';
  return detail;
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
  countRequest++;
  rna.countRevision++;
  rna.counts = null;
  rna.samples = rna.samples.map((sample) => ({ ...sample, status: 'running' }));
  rna.version++;
  await refreshSamples();
}

export function resetSamples() {
  clearInterval(polling);
  polling = undefined;
  deRequest++;
  countRequest++;
  pendingDeKey = '';
  rna.deBusy = false;
  rna.deError = null;
  rna.samples = [];
  rna.addErrors = [];
  rna.counts = null;
  rna.de = null;
  rna.all = null;
  rna.useBatch = false;
  rna.novel = null;
  rna.expanded = null;
  rna.version++;
}

let countRequest = 0;

export async function loadCounts() {
  const request = ++countRequest;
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
  if (request !== countRequest || app.genome?.id !== g.id || rna.library !== lib) return;
  const row = new Map<number, number>();
  c.features.forEach((f, i) => {
    row.set(f.id, i);
    for (const id of f.also ?? []) row.set(id, i);
  });
  rna.counts = { ...c, key, row };
  defaultComparison();
}

/** Expression values of every sample (one column each) in a unit. */
export function normalizedAll(counts: number[][], lengths: number[], unit: Unit): number[][] {
  if (unit === 'raw') return counts;
  if (unit === 'norm') {
    const f = medianRatioFactors(counts);
    return counts.map((col, j) => col.map((c) => c / f[j]));
  }
  if (unit === 'tmm') {
    const f = tmmFactors(counts);
    return counts.map((col, j) => {
      const total = (col.reduce((a, b) => a + b, 0) || 1) * f[j];
      return col.map((c) => (c * 1e6) / total);
    });
  }
  return counts.map((col) => {
    const total = col.reduce((a, b) => a + b, 0) || 1;
    if (unit === 'cpm') return col.map((c) => (c * 1e6) / total);
    if (unit === 'rpkm') return col.map((c, i) => (c * 1e9) / (total * Math.max(1, lengths[i])));
    const rates = col.map((c, i) => c / Math.max(1, lengths[i]));
    const rs = rates.reduce((a, b) => a + b, 0) || 1;
    return rates.map((r) => (r * 1e6) / rs);
  });
}

export const UNITS: Unit[] = ['cpm', 'tpm', 'rpkm', 'norm', 'tmm', 'raw'];
export const UNIT_LABEL: Record<Unit, string> = { raw: 'Raw counts', cpm: 'CPM', rpkm: 'RPKM / FPKM', tpm: 'TPM', norm: 'Normalised counts (DESeq2)', tmm: 'CPM with TMM (edgeR)' };
