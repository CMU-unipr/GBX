// User tracks: BED intervals, bedGraph/WIG signal, VCF variants.

import { call, isDesktop } from './api';
import { app, notify } from './store.svelte';

export interface TrackInfo {
  id: number;
  name: string;
  path: string;
  format: 'bed' | 'bedgraph' | 'wig' | 'vcf';
  kind: 'intervals' | 'signal' | 'variants';
  count: number;
  min: number;
  max: number;
  unmatched: string[];
  warnings: string[];
}
export interface Interval {
  start: number;
  end: number;
  strand: number;
  name: string;
  score: number | null;
}
export interface Variant {
  record: number;
  pos: number;
  id: string;
  reference: string;
  alt: string;
  qual: number | null;
  filter: string;
  depth: number | null;
  freq: number | null;
  kind: string;
  effect: string;
  gene: string | null;
  geneId: number | null;
  change: string;
  codon: string;
}
export type RegionData =
  | { kind: 'intervals'; items: Interval[] }
  | { kind: 'signal'; bins: (number | null)[] }
  | { kind: 'variants'; items: Variant[] };

export const TRACK_EXTENSIONS = ['bed', 'bedgraph', 'bdg', 'wig', 'vcf'];

export const tracks = $state({
  list: [] as TrackInfo[],
  hidden: [] as number[],
  filePaths: {} as Record<number, string>,
  /** region data per track, for the current view */
  region: {} as Record<number, { key: string; data: RegionData }>,
  version: 0,
});

/** Is this file a track (and not a genome or a BAM)? */
export function isTrackFile(name: string): boolean {
  const n = name.toLowerCase().replace(/\.gz$/, '');
  return TRACK_EXTENSIONS.some((e) => n.endsWith('.' + e));
}

function loaded(t: TrackInfo, quiet = false) {
  tracks.list = [...tracks.list.filter((x) => x.id !== t.id), t];
  tracks.version++;
  if (quiet) return;
  const extra = t.unmatched.length ? `; ${t.unmatched.length} sequence names did not match (${t.unmatched.slice(0, 3).join(', ')})` : '';
  notify(`Loaded ${t.name}: ${t.count.toLocaleString('en-US')} ${t.kind === 'variants' ? 'variants' : t.kind === 'signal' ? 'values' : 'intervals'}${extra}`, 'info', 7000);
}

export async function addTrackPaths(paths: string[], quiet = false): Promise<TrackInfo[]> {
  const g = app.genome;
  if (!g) return [];
  const added: TrackInfo[] = [];
  for (const path of paths) {
    if (app.genome?.id !== g.id) break;
    try {
      const track = await call<TrackInfo>('add_track', { genomeId: g.id, path });
      if (app.genome?.id !== g.id) break;
      tracks.filePaths[track.id] = path;
      loaded(track, quiet);
      added.push(track);
    } catch (e) {
      if (!quiet) notify(`${path.split(/[\\/]/).pop()}: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    }
  }
  return added;
}

export async function addTrackFiles(files: File[]) {
  const g = app.genome;
  if (!g) return;
  for (const f of files) {
    try {
      let text: string;
      if (f.name.toLowerCase().endsWith('.gz')) {
        const ds = new DecompressionStream('gzip');
        text = await new Response(f.stream().pipeThrough(ds)).text();
      } else text = await f.text();
      if (app.genome?.id !== g.id) return;
      const track = await call<TrackInfo>('add_track_text', { genomeId: g.id, name: f.name.replace(/\.gz$/i, ''), text });
      if (app.genome?.id !== g.id) return;
      loaded(track);
    } catch (e) {
      notify(`${f.name}: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    }
  }
}

/** Ask for track files (desktop dialog or browser file picker). */
export async function chooseTracks() {
  if (isDesktop) {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const r = await open({ multiple: true, filters: [{ name: 'Tracks (BED, bedGraph, WIG, VCF)', extensions: [...TRACK_EXTENSIONS, 'gz'] }] });
    if (r) addTrackPaths(Array.isArray(r) ? r : [r]);
  } else {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.accept = '.bed,.bedgraph,.bdg,.wig,.vcf,.gz';
    input.onchange = () => input.files && addTrackFiles([...input.files]);
    input.click();
  }
}

const requestedRegions = new Map<number, string>();

export async function removeTrack(id: number) {
  await call('remove_track', { trackId: id });
  tracks.list = tracks.list.filter((t) => t.id !== id);
  delete tracks.region[id];
  requestedRegions.delete(id);
  delete tracks.filePaths[id];
  tracks.hidden = tracks.hidden.filter((value) => value !== id);
  tracks.version++;
}

export function resetTracks() {
  requestedRegions.clear();
  tracks.list = [];
  tracks.hidden = [];
  tracks.filePaths = {};
  tracks.region = {};
  tracks.version++;
}

/** Fetch the data of every visible track for the current view. */
export async function loadTrackRegions(width: number) {
  const genomeId = app.genome?.id;
  if (genomeId === undefined) return;
  const r = app.record;
  const version = app.version;
  const start = app.start, end = app.end;
  const span = end - start;
  // Fetch a margin so small pans can reuse the render data.
  const a = Math.max(0, Math.floor(start - span * 0.5));
  const b = Math.ceil(end + span * 0.5);
  const bins = Math.min(4000, Math.max(50, Math.round(width * 2)));
  const stillOnRecord = () => app.genome?.id === genomeId && app.record === r && app.version === version;
  await Promise.all(tracks.list.map(async (track) => {
    if (tracks.hidden.includes(track.id)) return;
    const cached = tracks.region[track.id];
    if (cached) {
      const [rr, ca, cb, cbins, cv] = cached.key.split(':').map(Number);
      if (rr === r && cv === version && ca <= start && cb >= end &&
          (track.kind !== 'signal' || Math.abs((cb - ca) / cbins - (b - a) / bins) / ((b - a) / bins) < 0.5)) {
        requestedRegions.delete(track.id);
        return;
      }
    }
    const key = `${r}:${a}:${b}:${bins}:${version}`;
    if (requestedRegions.get(track.id) === key) return;
    requestedRegions.set(track.id, key);
    try {
      const data = await call<RegionData>('track_region', { trackId: track.id, record: r, start: a, end: b, bins });
      if (!stillOnRecord() || requestedRegions.get(track.id) !== key || !tracks.list.some((item) => item.id === track.id)) return;
      tracks.region[track.id] = { key, data };
      tracks.version++;
    } catch {
      /* Track or contig can change while the request is in flight. */
    } finally {
      if (requestedRegions.get(track.id) === key) requestedRegions.delete(track.id);
    }
  }));
}

export const EFFECT_COLORS: Record<string, string> = {
  nonsense: '#c0392b',
  'start lost': '#c0392b',
  'stop lost': '#c0392b',
  frameshift: '#c0392b',
  missense: '#e08a1e',
  'start changed': '#e08a1e',
  'REF mismatch': '#8a8f98',
  'in-frame insertion': '#e08a1e',
  'in-frame deletion': '#e08a1e',
  synonymous: '#2e9d5b',
  upstream: '#7c5cc4',
  'non-coding gene': '#3a6ea5',
  intergenic: '#8a96a3',
};
