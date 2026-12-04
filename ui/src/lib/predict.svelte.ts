// Predicted regulatory elements, operons and motif hits.

import { call } from './api';
import { app, notify } from './store.svelte';
import { rna } from './samples.svelte';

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
export interface Predictions {
  key: string;
  genes: PGene[];
  rbs: PRbs[];
  promoters: PPromoter[];
  terminators: PTerminator[];
  links: PLink[];
  operons: POperon[];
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
}

export const pred = $state({
  data: null as Predictions | null,
  busy: false,
  motif: null as null | { pattern: string; mismatches: number; hits: MotifHit[]; total: number },
  motifBusy: false,
});

export async function runPredictions(): Promise<void> {
  const g = app.genome;
  if (!g) return;
  const done = rna.samples.filter((s) => s.status === 'done');
  const key = `${g.id}:${app.version}:${rna.library}:${done.map((s) => s.id).join(',')}`;
  if (pred.data?.key === key || pred.busy) return;
  pred.busy = true;
  try {
    const r = await call<Omit<Predictions, 'key'>>('predict_elements', { genomeId: g.id, sampleIds: done.map((s) => s.id), library: rna.library });
    pred.data = { ...r, key };
  } catch (e) {
    notify(`Predictions: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    pred.busy = false;
  }
}

export async function runMotif(pattern: string, mismatches: number): Promise<void> {
  const g = app.genome;
  if (!g || !pattern.trim()) return;
  pred.motifBusy = true;
  try {
    const r = await call<{ hits: MotifHit[]; total: number }>('motif_search', { genomeId: g.id, pattern, mismatches, limit: 2000 });
    pred.motif = { pattern: pattern.trim().toUpperCase(), mismatches, ...r };
  } catch (e) {
    notify(`Motif search: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  } finally {
    pred.motifBusy = false;
  }
}

export function resetPredictions() {
  pred.data = null;
  pred.motif = null;
}
