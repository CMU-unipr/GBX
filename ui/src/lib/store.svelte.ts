// Application state (Svelte 5 runes) and navigation actions.

import { call } from './api';
import { bookmarkRecord, makeBookmark, type Bookmark } from './bookmarks';
import type { LocusNote, NoteDraft } from './notebook';
import type { TrackViewConfig } from './track-presets';
import type { FeatureDetail, FeatureLite, GenomeInfo, GotoResult, RecordInfo } from './types';


export type Theme = 'system' | 'light' | 'dark';

export interface Settings {
  theme: Theme;
  /** interface size: 0 = automatic (larger on 4K screens at 100% system scaling), else a zoom factor */
  uiScale: number;
  /** hide gene features already drawn by their CDS / RNA */
  mergeGenes: boolean;
  showGc: boolean;
  showGcSkew: boolean;
  /** marks of predicted promoters, RBS, terminators and operons */
  showPredictions: boolean;
  /** Artemis GC frame plot (GC at codon position 3 per frame) */
  showGcFrame: boolean;
  showFrames: boolean;
  showSequence: boolean;
  geneticCode: number;
  hiddenKinds: string[];
  /** text on gene arrows */
  labelBy: 'locus_tag' | 'gene' | 'product';
  /** Artemis-like base-level pane under the main view */
  showSeqPane: boolean;
  /** keep the sequence strip under the genome view also in low windows (otherwise it becomes a tab) */
  seqStripAlways: boolean;
  /** ask GitHub at start-up (at most once a day) whether a newer GBX exists */
  checkUpdates: boolean;
  /** processor cores for long searches: 0 = automatic (all but one) */
  threads: number;
}

const DEFAULT_SETTINGS: Settings = {
  theme: 'system',
  uiScale: 0,
  mergeGenes: true,
  showGc: true,
  showGcSkew: false,
  showPredictions: true,
  showGcFrame: false,
  showFrames: true,
  showSequence: true,
  geneticCode: 11,
  hiddenKinds: ['source'],
  labelBy: 'locus_tag',
  showSeqPane: true,
  seqStripAlways: false,
  checkUpdates: true,
  threads: 0,
};

function loadSettings(): Settings {
  try {
    const raw = localStorage.getItem('gbx.settings');
    if (raw) return { ...DEFAULT_SETTINGS, ...JSON.parse(raw) };
  } catch {
    /* storage unavailable */
  }
  return { ...DEFAULT_SETTINGS };
}

export function saveSettings() {
  try {
    localStorage.setItem('gbx.settings', JSON.stringify(app.settings));
  } catch {
    /* storage unavailable */
  }
}

export const app = $state({
  genome: null as GenomeInfo | null,
  record: 0,
  /** visible window, 0-based, fractional bp allowed */
  start: 0,
  end: 1,
  selected: null as number | null,
  /** region selected with Shift+drag, 0-based half-open */
  bookmarks: [] as Bookmark[],
  notes: [] as LocusNote[],
  noteDraft: null as NoteDraft | null,
  notesDirty: false,
  previousTrackView: null as TrackViewConfig | null,
  region: null as { record: number; start: number; end: number; kind?: string; strand?: number; regClass?: string } | null,
  detail: null as FeatureDetail | null,
  hoverPos: null as number | null,
  busy: false,
  message: '' as string,
  messageKind: 'info' as 'info' | 'error',
  railOpen: true,
  tableOpen: true,
  detailOpen: true,
  settings: loadSettings(),
  /** annotation changes not yet saved as GenBank */
  edits: 0,
  /** guide drawer */
  help: { open: false, topic: 'getting-started' as string | null },
  /** guided tour of the main areas (shown once after the first genome, or on request) */
  tour: false,
  /** centre of the sequence pane (0-based position) */
  lensCenter: 0,
  /** the feature whose first codon the sequence window is parked on, if any */
  lensAnchor: null as null | { start: number; end: number; strand: number },
  /** bases shown by the sequence pane (0 when hidden) */
  lensSpan: 0,
  /** primers to highlight in the view */
  primerMarks: null as { record: number; items: { start: number; end: number; strand: number; label: string }[] } | null,
  /** bumps when features of the current genome must be re-fetched */
  version: 0,
});

/** Minimum visible width in bp (≈ 12 px per base on a wide screen). */
const MIN_SPAN = 40;

let messageTimer: ReturnType<typeof setTimeout> | undefined;
export function notify(text: string, kind: 'info' | 'error' = 'info', ms = 4000) {
  app.message = text;
  app.messageKind = kind;
  clearTimeout(messageTimer);
  if (ms > 0) messageTimer = setTimeout(() => (app.message = ''), ms);
}

export function currentRecord(): RecordInfo | null {
  return app.genome?.records[app.record] ?? null;
}

/** Span shown when a genome is opened. */
const INITIAL_SPAN = 20_000;

export function setGenome(g: GenomeInfo) {
  app.genome = g;
  app.bookmarks = [];
  app.notes = [];
  app.noteDraft = null;
  app.notesDirty = false;
  app.edits = 0;
  app.previousTrackView = null;
  app.selected = null;
  app.detail = null;
  app.region = null;
  app.version++;
  app.railOpen = g.records.length > 1;
  // start on the largest record (usually the chromosome)
  let best = 0;
  g.records.forEach((r, i) => {
    if (r.length > g.records[best].length) best = i;
  });
  // start at a readable zoom (genes and labels visible), not the whole sequence
  const len = g.records[best].length;
  showRecord(best, 0, Math.min(len, INITIAL_SPAN));
  // the opening view is the first place of the history
  clearTimeout(historyTimer);
  historyTimer = undefined;
  last = { record: app.record, start: app.start, end: app.end };
}

export function startLocusNote() {
  const record = currentRecord();
  if (!record || app.noteDraft) return;
  const region = app.region?.record === app.record ? app.region : null;
  const feature = app.detail?.feature.record === app.record ? app.detail.feature : null;
  const locus = makeBookmark('Locus note', record, region?.start ?? feature?.start ?? app.start, region?.end ?? feature?.end ?? app.end);
  if (!locus || bookmarkRecord(locus, app.genome?.records ?? []) < 0) {
    notify('A locus note needs a valid interval on a uniquely named contig.', 'error');
    return;
  }
  app.noteDraft = {
    editing: null, locus, label: feature?.locusTag || feature?.name || `${record.name}:${locus.start + 1}–${locus.end}`,
    body: '', tags: '', status: 'candidate',
  };
}

export function showRecord(index: number, start?: number, end?: number) {
  const g = app.genome;
  if (!g || !g.records[index]) return;
  app.record = index;
  const len = g.records[index].length;
  setView(start ?? 0, end ?? len);
  app.lensCenter = Math.floor((app.start + app.end) / 2);
}

export function setView(start: number, end: number) {
  const len = currentRecord()?.length ?? 1;
  const minSpan = Math.min(MIN_SPAN, len);
  const span = Math.min(Math.max(end - start, minSpan), len);
  let s = end - start < minSpan ? (start + end) / 2 - span / 2 : start;
  s = Math.max(0, Math.min(s, len - span));
  // the sequence window stays on its bases while the view moves or zooms; when it would
  // leave the view, the edge of the view carries it along, so it is always in sight
  const half = Math.min(app.lensSpan, span) / 2;
  let lens = app.lensCenter;
  if (lens - half < s) lens = s + half;
  else if (lens + half > s + span) lens = s + span - half;
  app.start = s;
  app.end = s + span;
  if (Math.abs(lens - app.lensCenter) >= 0.5) {
    app.lensCenter = Math.round(lens);
    app.lensAnchor = null;
  }
}

/** Put the sequence window on the 5' end of a feature: its first codon is the first thing shown. */
export function lensToFeature(f: { start: number; end: number; strand: number }) {
  const span = app.lensSpan || 60, lead = Math.min(9, Math.floor(span / 6));
  const len = currentRecord()?.length ?? f.end;
  const c = f.strand < 0 ? f.end + lead - span / 2 : f.start - lead + span / 2;
  app.lensCenter = Math.round(Math.max(Math.min(span, len) / 2, Math.min(len - Math.min(span, len) / 2, c)));
  // remembered, so that the window stays on the first codon when the pane changes width
  app.lensAnchor = { start: f.start, end: f.end, strand: f.strand };
}

/** Slide the sequence strip; the genome view above follows when the strip gets to its edge. */
export function moveLens(center: number) {
  const len = currentRecord()?.length ?? 1;
  const half = Math.min(app.lensSpan, len) / 2;
  const c = Math.round(Math.max(half, Math.min(len - half, center)));
  const span = app.end - app.start;
  const margin = Math.min(span / 2, half + span * 0.03);
  let s = app.start;
  if (c < s + margin) s = c - margin;
  else if (c > s + span - margin) s = c + margin - span;
  s = Math.max(0, Math.min(s, len - span));
  app.lensCenter = c;
  app.lensAnchor = null;
  if (s !== app.start) {
    app.start = s;
    app.end = s + span;
  }
}

export function zoom(factor: number, centerBp?: number) {
  const c = centerBp ?? (app.start + app.end) / 2;
  const span = (app.end - app.start) * factor;
  const frac = (c - app.start) / (app.end - app.start);
  setView(c - span * frac, c - span * frac + span);
}

export function pan(deltaBp: number) {
  setView(app.start + deltaBp, app.end + deltaBp);
}

let detailRequest = 0;

export async function selectFeature(id: number | null) {
  const request = ++detailRequest;
  const genomeId = app.genome?.id;
  app.selected = id;
  app.detail = null;
  if (id !== null) app.region = null;
  if (id === null || genomeId === undefined) return;
  app.detailOpen = true;
  const isCurrent = () => detailRequest === request && app.genome?.id === genomeId && app.selected === id;
  try {
    const detail = await call<FeatureDetail>('get_feature', { genomeId, featureId: id });
    if (!isCurrent()) return;
    app.detail = detail;
  } catch (e) {
    if (isCurrent()) { app.selected = null; notify(String(e), 'error'); }
  }
}

/** Show a feature with some context around it and select it. */
export function focusFeature(f: Pick<FeatureLite, 'id' | 'record' | 'start' | 'end'> & { strand?: number }) {
  const len = app.genome?.records[f.record]?.length ?? 0;
  let s = f.start, e = f.end;
  if (e - s > len / 2) {
    // origin-crossing feature: show the whole record
    s = 0;
    e = len;
  } else {
    const pad = Math.max((e - s) * 0.6, 150);
    s -= pad;
    e += pad;
  }
  showRecord(f.record, s, e);
  selectFeature(f.id);
  // sequence pane on the start codon (5' end) of the feature
  lensToFeature(f as FeatureLite);
}

let gotoRequest = 0;

export async function goto(query: string): Promise<boolean> {
  const g = app.genome;
  if (!g || !query.trim()) return false;
  const request = ++gotoRequest;
  const isCurrent = () => gotoRequest === request && app.genome?.id === g.id;
  try {
    const r = await call<GotoResult | null>('goto', { genomeId: g.id, query, currentRecord: app.record });
    if (!isCurrent()) return false;
    if (!r) {
      notify(`No result for “${query.trim()}”`, 'error');
      return false;
    }
    if (r.type === 'feature' && r.featureId !== undefined) {
      focusFeature({ id: r.featureId, record: r.record, start: r.start, end: r.end });
    } else {
      void selectFeature(null);
      app.region = null;
      showRecord(r.record, r.start, r.end);
    }
    return true;
  } catch (e) {
    if (isCurrent()) notify(`Could not navigate to the locus: ${e instanceof Error ? e.message : e}`, 'error');
    return false;
  }
}

/** Switch between the light and the dark look, starting from what is on screen now. */
export function toggleTheme() {
  app.settings.theme = isDark() ? 'light' : 'dark';
  saveSettings();
}

/** Resolved theme for drawing. */
export function isDark(): boolean {
  const t = app.settings.theme;
  if (t === 'dark') return true;
  if (t === 'light') return false;
  return typeof matchMedia !== 'undefined' && matchMedia('(prefers-color-scheme: dark)').matches;
}

// --- navigation history (back / forward) ---
interface Place {
  record: number;
  start: number;
  end: number;
}
const back: Place[] = [];
const fwd: Place[] = [];
let last: Place | null = null;
let historyTimer: ReturnType<typeof setTimeout> | undefined;

/** Called by the view after it settles on a place. */
function storePlace() {
  historyTimer = undefined;
  const p = { record: app.record, start: app.start, end: app.end };
  if (last && last.record === p.record && Math.abs(last.start - p.start) < 1 && Math.abs(last.end - p.end) < 1) return;
  if (last) back.push(last);
  if (back.length > 100) back.shift();
  fwd.length = 0;
  last = p;
}

export function recordPlace() {
  clearTimeout(historyTimer);
  // the first place of a genome is remembered at once, so Back can return to it
  if (!last) {
    last = { record: app.record, start: app.start, end: app.end };
    return;
  }
  historyTimer = setTimeout(storePlace, 700);
}

/** record a pending place now (Back pressed right after moving) */
function flushPlace() {
  if (historyTimer !== undefined) {
    clearTimeout(historyTimer);
    storePlace();
  }
}

export function historyBack() {
  flushPlace();
  const p = back.pop();
  if (!p) return;
  if (last) fwd.push(last);
  last = p;
  showRecord(p.record, p.start, p.end);
}

export function historyForward() {
  flushPlace();
  const p = fwd.pop();
  if (!p) return;
  if (last) back.push(last);
  last = p;
  showRecord(p.record, p.start, p.end);
}

export function resetHistory() {
  clearTimeout(historyTimer);
  back.length = 0;
  fwd.length = 0;
  last = null;
}

export function selectRegion(start: number, end: number, hint?: { kind?: string; strand?: number; regClass?: string }) {
  app.selected = null;
  app.detail = null;
  app.region = { record: app.record, start: Math.max(0, Math.floor(start)), end: Math.ceil(end), ...(hint ?? {}) };
  app.detailOpen = true;
}

/** Select the next (+1) or previous (-1) feature on the current sequence. */
export async function stepFeature(direction: 1 | -1) {
  const g = app.genome;
  if (!g) return;
  const current = app.detail && app.detail.feature.record === app.record ? app.selected : null;
  const f = await call<FeatureLite | null>('neighbor_feature', {
    genomeId: g.id,
    record: app.record,
    featureId: current,
    // without a selection, step from the centre of the view (not from its edge)
    position: Math.floor((app.start + app.end) / 2),
    direction,
    hiddenKinds: app.settings.hiddenKinds,
    mergeGenes: app.settings.mergeGenes,
  });
  if (!f) {
    notify(direction > 0 ? 'No next feature on this sequence' : 'No previous feature on this sequence');
    return;
  }
  // keep the current zoom if the feature fits, otherwise frame it
  const span = app.end - app.start;
  if (f.end - f.start < span * 0.9 && !f.wraps) {
    const c = (f.start + f.end) / 2;
    setView(c - span / 2, c + span / 2);
    selectFeature(f.id);
  } else {
    focusFeature(f);
  }
  recordPlace();
}

export function openHelp(id: string) {
  app.help.topic = id;
  app.help.open = true;
}

/** Show the previous (-1) or next (+1) record. */
export function stepRecord(direction: 1 | -1) {
  const g = app.genome;
  if (!g) return;
  const i = app.record + direction;
  if (i >= 0 && i < g.records.length) {
    showRecord(i);
    recordPlace();
  }
}
