// Predicted regulatory elements, operons and motif hits.

import { call } from './api';
import { app, notify } from './store.svelte';
import { rna } from './samples.svelte';
import type { RegulatoryEvidence } from './regulation';

export interface PGene {
  id: number;
  label: string;
  record: number;
  start: number;
  end: number;
  strand: number;
  kind: string;
}
export interface PRbs {
  gene: number;
  site: string;
  start: number;
  end: number;
  score: number;
  spacing: number;
  startCodon: string;
  strength: 'strong' | 'weak' | 'none';
}
export interface PPromoter {
  /** found next to the transcript start read from RNA-seq coverage */
  atTranscriptStart?: boolean;
  gene: number;
  record: number;
  strand: number;
  box35: number;
  box10: number;
  seq35: string;
  seq10: string;
  spacer: number;
  score: number;
  distance: number;
  extended: boolean;
}
export interface PTerminator {
  gene: number;
  record: number;
  strand: number;
  start: number;
  end: number;
  stem: number;
  loopLen: number;
  dg: number;
  tailT: number;
  structure: string;
  distance: number;
}
export interface PLink {
  left: number;
  right: number;
  distance: number;
  rnaRatio: number | null;
  terminator: boolean;
  sameOperon: boolean;
  reason: string;
}
export interface POperon {
  record: number;
  strand: number;
  start: number;
  end: number;
  genes: number[];
  evidence: 'rna-seq' | 'distance';
}
export interface PUnit {
  record: number; strand: number; start: number; end: number; genes: number[];
  txStart: number | null; txEnd: number | null; utr5: number | null; utr3: number | null; open5: boolean; open3: boolean; depth: number | null;
}
export interface Predictions {
  key: string;
  genes: PGene[];
  rbs: PRbs[];
  promoters: PPromoter[];
  terminators: PTerminator[];
  links: PLink[];
  operons: POperon[];
  units: PUnit[];
  usedRnaSeq: boolean;
}
export interface MotifHit {
  record: number;
  start: number;
  end: number;
  strand: number;
  seq: string;
  mismatches: number;
  context: string;
  /** with a matrix from known sites: % of the best possible score */
  score?: number;
}

export const pred = $state({
  data: null as Predictions | null,
  busy: false,
  error: '',
  evidence: [] as RegulatoryEvidence[],
  motif: null as null | { pattern: string; mismatches: number; hits: MotifHit[]; total: number; matrix?: { sites: number; minScore: number } },
  motifBusy: false,
});

function predictionInputs() {
  const genomeId = app.genome?.id;
  if (genomeId === undefined) return null;
  const sampleIds = rna.samples.filter((sample) => sample.status === 'done').map((sample) => sample.id);
  const library = rna.library;
  const key = JSON.stringify([genomeId, app.version, rna.countRevision, library, sampleIds]);
  return { key, args: { genomeId, sampleIds, library } };
}

export function currentPredictions(): Predictions | null {
  return pred.data?.key === predictionInputs()?.key ? pred.data : null;
}

let pendingPrediction = '';
let predictionRequest = 0;
let motifRequest = 0;

export async function runPredictions(): Promise<void> {
  const input = predictionInputs();
  if (!input || input.key === pendingPrediction || pred.data?.key === input.key) return;
  const { key, args } = input;
  const request = ++predictionRequest;
  pendingPrediction = key;
  pred.data = null;
  pred.error = '';
  pred.busy = true;
  try {
    const result = await call<Omit<Predictions, 'key'>>('predict_elements', args);
    if (request === predictionRequest && predictionInputs()?.key === key) pred.data = { ...result, key };
  } catch (e) {
    if (request === predictionRequest && predictionInputs()?.key === key) {
      pred.error = e instanceof Error ? e.message : String(e);
    }
  } finally {
    if (request === predictionRequest) {
      pendingPrediction = '';
      pred.busy = false;
    }
  }
}

export async function runMotif(pattern: string, mismatches: number): Promise<void> {
  const g = app.genome;
  pattern = pattern.trim().toUpperCase();
  if (!g || !pattern) return;
  const version = app.version;
  const request = ++motifRequest;
  const current = () => request === motifRequest && app.genome?.id === g.id && app.version === version;
  pred.motif = null;
  pred.motifBusy = true;
  try {
    const r = await call<{ hits: MotifHit[]; total: number }>('motif_search', { genomeId: g.id, pattern, mismatches, limit: 2000 });
    if (current()) pred.motif = { pattern, mismatches, ...r };
  } catch (e) {
    if (current()) notify(`Motif search: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    if (request === motifRequest) pred.motifBusy = false;
  }
}

export function resetPredictions() {
  predictionRequest++;
  motifRequest++;
  pendingPrediction = '';
  pred.data = null;
  pred.error = '';
  pred.busy = false;
  pred.motif = null;
  pred.motifBusy = false;
  pred.evidence = [];
}

/** Search with a matrix built from known sites of the same length, one per line. */
export async function runMatrix(sites: string[], minScore: number): Promise<void> {
  const g = app.genome;
  if (!g || sites.length < 2) return;
  const version = app.version;
  const request = ++motifRequest;
  const current = () => request === motifRequest && app.genome?.id === g.id && app.version === version;
  pred.motif = null;
  pred.motifBusy = true;
  try {
    const r = await call<{ hits: MotifHit[]; total: number; consensus: string; sites: number }>('motif_search', { genomeId: g.id, sites, minScore, limit: 2000 });
    if (current()) pred.motif = { pattern: r.consensus, mismatches: 0, hits: r.hits, total: r.total, matrix: { sites: r.sites, minScore } };
  } catch (e) {
    if (current()) notify(`Motif search: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    if (request === motifRequest) pred.motifBusy = false;
  }
}
