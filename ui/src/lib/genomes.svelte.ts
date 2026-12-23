// Several genomes open at once, one tab each (like the sheets of a workbook).
// The engine keeps every open genome with its samples and tracks; switching tab
// saves what the interface holds for the current genome and restores the other.
import { call } from './api';
import { app } from './store.svelte';
import { rna, refreshSamples, resetSamples } from './samples.svelte';
import { tracks, resetTracks } from './tracks.svelte';
import { pred, resetPredictions } from './predict.svelte';
import { picks, clearPicks } from './selection.svelte';
import type { GenomeInfo } from './types';

export const tabs = $state({ list: [] as GenomeInfo[] });

interface Snap {
  app: Record<string, unknown>;
  rna: Record<string, unknown>;
  tracks: Record<string, unknown>;
  pred: Record<string, unknown>;
  picks: number[];
}
const snaps = new Map<number, Snap>();

// genome-specific fields of the app store (window layout and settings are shared)
const APP_KEYS = ['record', 'start', 'end', 'selected', 'bookmarks', 'notes', 'noteDraft', 'notesDirty', 'previousTrackView', 'region', 'detail', 'edits', 'primerMarks', 'railOpen'] as const;

function snapshot(): Snap {
  const a: Record<string, unknown> = {};
  for (const k of APP_KEYS) a[k] = $state.snapshot(app[k]);
  return {
    app: a,
    // work in progress is not part of what is remembered: it would look busy for ever when the tab comes back
    rna: { ...($state.snapshot(rna) as Record<string, unknown>), deBusy: false, allBusy: 0, novelBusy: false },
    tracks: $state.snapshot(tracks) as Record<string, unknown>,
    pred: { ...($state.snapshot(pred) as Record<string, unknown>), busy: false, motifBusy: false },
    picks: [...picks.ids],
  };
}

/** Remember a genome that has just been opened (it becomes the active tab). */
export function addTab(g: GenomeInfo) {
  const i = tabs.list.findIndex((t) => t.id === g.id);
  if (i >= 0) tabs.list[i] = g;
  else tabs.list.push(g);
}

/** Before another genome becomes active: keep the state of the current one. */
export function stashActive() {
  if (app.genome) snaps.set(app.genome.id, snapshot());
}

/** Is there a saved state for this genome (it was open in a tab before)? */
export const hasSnapshot = (id: number) => snaps.has(id);

/** Make an already open genome the active one, as it was left. */
export function activate(id: number): boolean {
  const g = tabs.list.find((t) => t.id === id);
  if (!g || app.genome?.id === id) return false;
  stashActive();
  const s = snaps.get(id);
  resetSamples();
  resetTracks();
  resetPredictions();
  clearPicks();
  app.genome = g;
  if (s) {
    Object.assign(app, s.app);
    Object.assign(rna, s.rna);
    Object.assign(tracks, s.tracks);
    Object.assign(pred, s.pred);
    picks.ids = s.picks;
  }
  app.version++;
  rna.version++;
  tracks.version++;
  refreshSamples().catch(() => {});
  return true;
}

/** Forget a tab; the caller closes the genome in the engine. */
export function dropTab(id: number) {
  snaps.delete(id);
  tabs.list = tabs.list.filter((t) => t.id !== id);
}

export async function closeInEngine(id: number) {
  await call('close_genome', { genomeId: id }).catch(() => {});
}

/** Short label for a tab: organism or file name. */
export function tabLabel(g: GenomeInfo): string {
  const r = g.records.reduce((a, b) => (b.length > a.length ? b : a), g.records[0]);
  const org = r?.organism?.trim();
  if (!org) return g.name;
  if (org.length <= 34) return org;
  // "Salmonella enterica subsp. enterica serovar Typhimurium str. LT2" → "Salmonella enterica LT2"
  const w = org.split(/\s+/);
  return `${w[0]} ${w[1] ?? ''} ${w.length > 3 ? w[w.length - 1] : w[2] ?? ''}`.trim();
}
