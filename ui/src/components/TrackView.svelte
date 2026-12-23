<script lang="ts">
  import { unzoom } from '../lib/ui-scale.svelte';
  import { onMount } from 'svelte';
  import { app, currentRecord, focusFeature, isDark, pan, recordPlace, selectFeature, selectRegion, setView, zoom, lensToFeature, moveLens } from '../lib/store.svelte';
  import { ViewData, SEQ_MAX_SPAN } from '../lib/viewdata';
  import { kindStyle, BASE_COLORS } from '../lib/colors';
  import { aaAt, codeById, complement, forwardFrame, reverseFrame } from '../lib/seq';
  import { bp, num, strandSymbol, tickLabel } from '../lib/format';
  import type { FeatureLite } from '../lib/types';
  import { rna, conditionColor, libraryOf, type Sample } from '../lib/samples.svelte';
  import { CoverageData, READS_MAX_SPAN, type ReadView } from '../lib/covdata';
  import { canvasPng } from '../lib/figure';
  import { currentPredictions } from '../lib/predict.svelte';
  import type { Predictions } from '../lib/predict.svelte';
  import { tracks, loadTrackRegions, EFFECT_COLORS, type TrackInfo } from '../lib/tracks.svelte';
  import { currentHits } from '../lib/tools.svelte';
  import { picks, setPicks, togglePick, clearPicks, openFeatureMenu, addKey } from '../lib/selection.svelte';

  // ---- layout (CSS pixels) ----
  const RULER_H = 30;
  let GC_H = 64;
  let SKEW_H = 44;
  let GCF_H = 70;
  const LANE_H = 26; // preferred lane height; shrinks to fit the panel
  const MIN_LANE_H = 17;
  let FRAME_H = 19;
  let SEQ_H = 42;
  const MAX_LANES = 14;
  /** px per base from which bases are written as letters */
  const LETTERS_PPB = 5.5;
  /** px per codon from which amino acids are written as letters */
  const AA_CODON_PX = 9.5;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(800);
  let height = $state(300);
  let tick = $state(0); // bumped when data arrives
  let tooltip = $state<{ x: number; y: number; f: FeatureLite } | null>(null);
  let cursor = $state('grab');

  const data = new ViewData(() => tick++);
  const cov = new CoverageData(() => tick++);
  let COV_H = 60;
  const COV_HEAD_H = 26;
  const MAX_READ_ROWS = 36;

  interface CovTrack {
    s: Sample;
    /** samples averaged in this track (one, or all replicates of a condition) */
    members: Sample[];
    label: string;
    y: number;
    readsY: number;
    rowH: number;
    rows: ReadView[][];
  }
  let covTracks: CovTrack[] = [];
  /** header row of the RNA-seq block (click folds/unfolds it); null when there are no samples */
  let covHead: { y: number; n: number } | null = null;
  /** tracks hidden below the visible part of the view (for the "tracks below" hint) */
  let below = $state({ count: 0, y: 0, what: '' });
  function updateBelow() {
    if (!host) return;
    const bottom = host.scrollTop + host.clientHeight;
    const cov = covTracks.filter((t) => t.y + 12 > bottom);
    const usr = userRows.filter((r) => r.y + 12 > bottom);
    const n = cov.length + usr.length;
    const first = Math.min(...cov.map((t) => t.y), ...usr.map((r) => r.y), Infinity);
    const what = [cov.length ? 'RNA-seq' : '', usr.length ? 'your tracks' : ''].filter(Boolean).join(' and ');
    if (n !== below.count || what !== below.what || (n && first !== below.y)) below = { count: n, y: n ? first : 0, what };
  }
  let covMax = 1;
  let covTip = $state<{ x: number; y: number; lines: string[] } | null>(null);

  /** Coverage of the transcript strands (+, −) for a sample, from fragment strands. */
  function transcriptStrands(s: Sample, fw: number, rv: number): [number, number] {
    const lib = libraryOf(s);
    if (lib === 'reverse') return [rv, fw];
    if (lib === 'forward') return [fw, rv];
    return [fw + rv, 0];
  }
  function normFactor(s: Sample): number {
    return rna.normalize && s.result ? 1e6 / Math.max(1, s.result.fragments) : 1;
  }
  /** Transcript-strand depth (+, −) of a track at bin i: the mean of its members. */
  function trackValue(t: CovTrack, i: number): [number, number] | null {
    let p = 0, m = 0, n = 0;
    for (const s of t.members) {
      const c = cov.cov.get(s.id);
      if (!c || c.record !== app.record || i >= c.forward.length) continue;
      const k = normFactor(s);
      const [a, b] = transcriptStrands(s, c.forward[i], c.reverse[i]);
      p += a * k;
      m += b * k;
      n++;
    }
    return n ? [p / n, m / n] : null;
  }

  /** Text drawn on a gene, following Settings → Gene labels. */
  function labelOf(f: FeatureLite): string {
    const by = app.settings.labelBy;
    let t = by === 'locus_tag' ? f.locusTag : by === 'gene' ? f.gene : f.product;
    if (!t) t = f.name;
    return t.length > 42 ? t.slice(0, 40) + '…' : t;
  }

  function packReads(list: ReadView[], ppbv: number): ReadView[][] {
    const rows: ReadView[][] = [];
    const ends: number[] = [];
    const gap = 3 / Math.max(ppbv, 1e-9);
    for (const r of list) {
      if (r.e < app.start || r.s > app.end) continue;
      let i = ends.findIndex((e) => e + gap <= r.s);
      if (i < 0) {
        if (rows.length >= MAX_READ_ROWS) continue;
        i = rows.length;
        rows.push([]);
        ends.push(0);
      }
      rows[i].push(r);
      ends[i] = r.e;
    }
    return rows;
  }

  interface Hit {
    x0: number;
    x1: number;
    y0: number;
    y1: number;
    f: FeatureLite;
  }
  let hits: Hit[] = [];
  let lastGenome = -1;
  let laneH = LANE_H;

  const sans = '"Inter", system-ui, sans-serif';
  const mono = '"Azeret Mono", ui-monospace, monospace';

  function bpPerPx() {
    return (app.end - app.start) / Math.max(1, width);
  }
  function X(pos: number) {
    return ((pos - app.start) / (app.end - app.start)) * width;
  }
  function posAt(x: number) {
    return app.start + (x / width) * (app.end - app.start);
  }

  function palette() {
    const cs = getComputedStyle(host);
    const v = (n: string) => cs.getPropertyValue(n).trim();
    return {
      bg: v('--track-bg'),
      ink: v('--ink'),
      muted: v('--ink-muted'),
      faint: v('--ink-faint'),
      line: v('--line'),
      band: v('--band'),
      accent: v('--accent'),
      stop: v('--stop'),
      start: v('--start-codon'),
      gc: v('--gc'),
      dark: exportScale === 0 && isDark(),
    };
  }
  type Pal = ReturnType<typeof palette>;

  // ------- feature filtering & lane packing -------
  function visibleFeatures(): FeatureLite[] {
    const hidden = new Set(app.settings.hiddenKinds);
    const merge = app.settings.mergeGenes;
    const a = app.start, b = app.end;
    return data.features.filter((f) => {
      if (hidden.has(f.kind)) return false;
      if (merge && f.kind === 'gene' && f.hasChild) return false;
      if (f.wraps && f.spans) return f.spans.some((s) => s[0] < b && s[1] > a);
      return f.start < b && f.end > a;
    });
  }

  interface Placed {
    f: FeatureLite;
    lane: number;
    /** label drawn after the glyph (outside) */
    outside: boolean;
    /** free pixels after the glyph in its lane */
    room: number;
  }

  const CODING = new Set(['CDS', 'gene', 'mRNA', 'exon']);
  const RNA_KINDS = new Set(['rRNA', 'tRNA', 'ncRNA', 'tmRNA', 'misc_RNA', 'RNase_P_RNA', 'SRP_RNA', 'antisense_RNA']);
  const LABEL_FONT = `600 11.5px ${sans}`;

  function pack(ctx: CanvasRenderingContext2D, list: FeatureLite[]): { placed: Placed[]; lanes: number } {
    // Far out, packing thousands of 1-px features is noise: one lane for
    // coding features and one for everything else.
    if (bpPerPx() > 250) {
      const placed = list.map((f) => ({ f, lane: CODING.has(f.kind) || RNA_KINDS.has(f.kind) ? 0 : 1, outside: false, room: 0 }));
      placed.sort((p, q) => p.lane - q.lane);
      return { placed, lanes: placed.some((p) => p.lane === 1) ? 2 : 1 };
    }
    ctx.font = LABEL_FONT;
    const withLabels = bpPerPx() <= 60;
    // Genes (CDS, RNAs) go in the lanes next to the DNA, other features
    // (regulatory, repeats, mobile elements...) in lanes further out. A new
    // lane is opened only when features really overlap, never for a label.
    const isGene = (f: FeatureLite) => CODING.has(f.kind) || RNA_KINDS.has(f.kind);
    const placed: Placed[] = [];
    let geneLanes = 0;
    const groups = [list.filter(isGene), list.filter((f) => !isGene(f))];
    for (const [gi, group] of groups.entries()) {
      const sorted = [...group].sort((p, q) => p.start - q.start || q.end - p.end);
      const ends: number[] = [];
      const mine: Placed[] = [];
      for (const f of sorted) {
        const x0 = f.wraps ? -1e9 : X(f.start);
        const x1 = f.wraps ? 1e9 : X(f.end);
        // a new lane only for a real overlap: genes that touch or overlap by a few
        // bases (common in operons, e.g. ATGA) share the lane
        const fs = f.wraps ? -1e15 : f.start, fe = f.wraps ? 1e15 : f.end;
        let lane = ends.findIndex((e) => e - 30 <= fs);
        if (lane < 0) {
          if (ends.length < MAX_LANES) {
            lane = ends.length;
            ends.push(fe);
          } else {
            lane = ends.indexOf(Math.min(...ends));
            ends[lane] = Math.max(ends[lane], fe);
          }
        } else ends[lane] = fe;
        let outside = false;
        if (withLabels && !f.wraps) outside = ctx.measureText(labelOf(f)).width + 14 > x1 - x0;
        mine.push({ f, lane: lane + (isGene(f) ? 0 : geneLanes), outside, room: 1e9 });
      }
      // free space after each feature in its lane, for a label written outside
      const byLane = new Map<number, Placed[]>();
      for (const p of mine) byLane.set(p.lane, [...(byLane.get(p.lane) ?? []), p]);
      for (const arr of byLane.values())
        for (let i = 0; i < arr.length; i++) {
          const x1 = X(arr[i].f.end);
          arr[i].room = i + 1 < arr.length ? X(arr[i + 1].f.start) - x1 : width - x1;
        }
      if (gi === 0) geneLanes = ends.length;
      placed.push(...mine);
    }
    const lanes = placed.reduce((m, p) => Math.max(m, p.lane + 1), 1);
    return { placed, lanes };
  }

  /** Reading-frame row of each span of a CDS (Artemis-style frame view). */
  function cdsFrames(f: FeatureLite, recLen: number): { s: number; e: number; frame: number }[] {
    const spans: [number, number, number][] = f.spans ?? [[f.start, f.end, f.strand]];
    const out: { s: number; e: number; frame: number }[] = [];
    // spans arrive in biological order; consumed nt sets the phase of the next span
    let acc = -((f.codonStart ?? 1) - 1);
    for (const [s, e, st] of spans) {
      const skip = (((-acc) % 3) + 3) % 3; // bases before the first full codon
      if (st >= 0) {
        const first = s + skip;
        out.push({ s, e, frame: forwardFrame(first) });
      } else {
        const lastEnd = e - skip; // codon ends here on the reverse strand
        out.push({ s, e, frame: reverseFrame(lastEnd - 3, recLen) });
      }
      acc += e - s;
    }
    return out;
  }

  // ------- user tracks -------
  const USER_H: Record<TrackInfo['kind'], number> = { intervals: 38, signal: 54, variants: 40 };
  let userRows: { t: TrackInfo; y: number; h: number }[] = [];

  function drawUserTracks(ctx: CanvasRenderingContext2D, P: Pal) {
    for (const r of userRows) {
      const d = tracks.region[r.t.id]?.data;
      ctx.fillStyle = P.band;
      ctx.globalAlpha = 0.5;
      ctx.fillRect(0, r.y, width, r.h - 2);
      ctx.globalAlpha = 1;
      if (d?.kind === 'signal') {
        const key = tracks.region[r.t.id].key.split(':').map(Number);
        const [, a, b] = key;
        const n = d.bins.length;
        const mx = Math.max(r.t.max, 1e-9), mn = Math.min(0, r.t.min);
        const top = r.y + 14, h = r.h - 18;
        const Y = (v: number) => top + h - ((v - mn) / (mx - mn)) * h;
        if (mn < 0) {
          ctx.strokeStyle = P.muted;
          ctx.globalAlpha = 0.5;
          ctx.beginPath();
          ctx.moveTo(0, Math.round(Y(0)) + 0.5);
          ctx.lineTo(width, Math.round(Y(0)) + 0.5);
          ctx.stroke();
        }
        ctx.fillStyle = '#3a6ea5';
        ctx.globalAlpha = 0.75;
        for (let i = 0; i < n; i++) {
          const v = d.bins[i];
          if (v === null) continue;
          const x0 = X(a + ((b - a) * i) / n), x1 = X(a + ((b - a) * (i + 1)) / n);
          if (x1 < 0 || x0 > width) continue;
          const y0 = Y(Math.max(0, v)), y1 = Y(Math.min(0, v));
          ctx.fillRect(x0, Math.min(y0, y1), Math.max(1, x1 - x0), Math.max(1, Math.abs(y1 - y0)));
        }
        ctx.globalAlpha = 1;
      } else if (d?.kind === 'intervals') {
        // up to 2 rows of boxes, names inside when they fit
        const rowsEnd: number[] = [];
        ctx.font = `11px ${sans}`;
        for (const it of d.items) {
          const x0 = X(it.start), x1 = Math.max(X(it.end), x0 + 1.5);
          if (x1 < 0 || x0 > width) continue;
          let row = rowsEnd.findIndex((e) => e + 2 <= x0);
          if (row < 0) {
            row = rowsEnd.length < 2 ? rowsEnd.length : 1;
            rowsEnd[row] = x1;
          } else rowsEnd[row] = x1;
          const yy = r.y + 14 + row * 11;
          ctx.fillStyle = it.strand < 0 ? '#c2417a' : it.strand > 0 ? '#2f73c0' : '#5b6b7a';
          ctx.globalAlpha = 0.8;
          ctx.fillRect(x0, yy, x1 - x0, 9);
          ctx.globalAlpha = 1;
          if (it.name && x1 - x0 > ctx.measureText(it.name).width + 6) {
            ctx.fillStyle = '#fff';
            ctx.fillText(it.name, x0 + 3, yy + 8);
          }
        }
      } else if (d?.kind === 'variants') {
        const base = r.y + r.h - 6;
        for (const v of d.items) {
          const x0 = X(v.pos), x1 = Math.max(X(v.pos + v.reference.length), x0 + 2);
          if (x1 < -4 || x0 > width + 4) continue;
          const xc = (x0 + x1) / 2;
          const c = EFFECT_COLORS[v.effect] ?? '#5b6b7a';
          const hgt = 8 + (v.freq ?? 1) * (r.h - 26);
          ctx.strokeStyle = c;
          ctx.lineWidth = 1.5;
          ctx.beginPath();
          ctx.moveTo(xc, base);
          ctx.lineTo(xc, base - hgt);
          ctx.stroke();
          ctx.fillStyle = c;
          ctx.beginPath();
          ctx.arc(xc, base - hgt, 3.2, 0, Math.PI * 2);
          ctx.fill();
          if (x1 - x0 > 4) {
            ctx.globalAlpha = 0.3;
            ctx.fillRect(x0, base - 2, x1 - x0, 3);
            ctx.globalAlpha = 1;
          }
        }
        ctx.lineWidth = 1;
      }
      // label chip
      ctx.font = `600 11px ${sans}`;
      const label = `${r.t.name}${d?.kind === 'signal' ? `  ·  max ${fmtDepth(r.t.max)}` : ''}`;
      const tw = ctx.measureText(label).width;
      ctx.fillStyle = P.bg;
      ctx.globalAlpha = 0.85;
      ctx.fillRect(4, r.y + 1, tw + 10, 13);
      ctx.globalAlpha = 1;
      ctx.fillStyle = P.muted;
      ctx.fillText(label, 9, r.y + 11);
    }
  }

  function userTip(r: { t: TrackInfo; y: number; h: number }, x: number): string[] {
    const d = tracks.region[r.t.id]?.data;
    const pos = posAt(x);
    const tol = bpPerPx() * 4;
    if (d?.kind === 'variants') {
      const v = d.items.filter((v) => pos >= v.pos - tol && pos <= v.pos + v.reference.length + tol).slice(0, 3);
      return v.flatMap((v) => [
        `${num(v.pos + 1)}  ${v.reference}>${v.alt}  ·  ${v.effect}${v.gene ? ` in ${v.gene}` : ''}`,
        `${v.change}${v.codon ? `  (${v.codon})` : ''}${v.freq !== null ? `  ·  frequency ${Math.round(v.freq * 100)}%` : ''}${v.depth !== null ? `  ·  depth ${v.depth}` : ''}`,
      ]);
    }
    if (d?.kind === 'intervals') {
      return d.items.filter((it) => pos >= it.start - tol && pos <= it.end + tol).slice(0, 4).map((it) => `${it.name || '(no name)'}  ${num(it.start + 1)}–${num(it.end)}${it.strand ? ` (${it.strand > 0 ? '+' : '−'})` : ''}${it.score !== null ? `  score ${it.score}` : ''}`);
    }
    if (d?.kind === 'signal') {
      const [, a, b] = tracks.region[r.t.id].key.split(':').map(Number);
      const i = Math.floor(((pos - a) / (b - a)) * d.bins.length);
      const v = d.bins[i];
      return v === null || v === undefined ? [] : [`${r.t.name}: ${fmtDepth(v)} at ${num(Math.floor(pos) + 1)}`];
    }
    return [];
  }

  $effect(() => {
    void app.record;
    void app.start;
    void app.end;
    void app.version;
    void tracks.list.length;
    void tracks.hidden.length;
    if (tracks.list.length) loadTrackRegions(width);
  });

  // ------- drawing -------
  let raf = 0;
  /** pixel ratio used while exporting an image (0 = screen) */
  let exportScale = 0;

  /** PNG of the whole view (all tracks) at `scale` times the screen size. */
  export async function exportPng(scale = 3): Promise<Uint8Array> {
    // Saved images always use the light colours, which print well, whatever the
    // look on screen. The canvas is copied when the PNG is requested, so the
    // screen is redrawn at once and the light drawing is never shown.
    const root = document.documentElement, look = root.dataset.theme;
    exportScale = scale;
    let png: Promise<Uint8Array>;
    try {
      root.dataset.theme = 'light';
      app.hoverPos = null;
      tooltip = null;
      covTip = null;
      draw();
      png = canvasPng(canvas);
    } finally {
      root.dataset.theme = look;
      exportScale = 0;
      draw();
    }
    return await png;
  }
  function schedule() {
    if (!raf) raf = requestAnimationFrame(draw);
  }

  let stripeCache: { color: string; pattern: CanvasPattern } | null = null;
  function stripes(ctx: CanvasRenderingContext2D, color: string): CanvasPattern | string {
    if (stripeCache && stripeCache.color === color) return stripeCache.pattern;
    const c = document.createElement('canvas');
    c.width = c.height = 6;
    const g = c.getContext('2d')!;
    g.strokeStyle = color;
    g.globalAlpha = 0.55;
    g.lineWidth = 1.5;
    g.beginPath();
    g.moveTo(0, 6);
    g.lineTo(6, 0);
    g.stroke();
    const p = ctx.createPattern(c, 'repeat');
    if (!p) return color;
    stripeCache = { color, pattern: p };
    return p;
  }

  function draw() {
    raf = 0;
    const rec = currentRecord();
    const g = app.genome;
    if (!canvas || !rec || !g) return;
    const ctx = canvas.getContext('2d')!;
    const P = palette();
    const span = app.end - app.start;
    const ppb = width / span; // px per base
    const hasSeq = rec.hasSequence;
    const showGc = app.settings.showGc && hasSeq;
    const showSkew = app.settings.showGcSkew && hasSeq;
    const showGcFrame = app.settings.showGcFrame && hasSeq && span <= SEQ_MAX_SPAN;
    const showFrames = app.settings.showFrames && hasSeq && span <= SEQ_MAX_SPAN;
    const framesHint = app.settings.showFrames && hasSeq && span > SEQ_MAX_SPAN;
    const seqReady = hasSeq && span <= SEQ_MAX_SPAN && data.hasSequenceFor(app.record, app.start, app.end);

    // features & lanes
    const vis = visibleFeatures();
    const fwd = pack(ctx, vis.filter((f) => f.strand >= 0));
    const rev = pack(ctx, vis.filter((f) => f.strand < 0));

    // RNA-seq tracks: coverage per sample, reads for the expanded one
    const doneSamples = rna.samples.filter((s) => s.status === 'done');
    const visTracks = tracks.list.filter((t) => !tracks.hidden.includes(t.id));
    const userH = visTracks.reduce((h, t) => h + USER_H[t.kind], visTracks.length ? 6 : 0);
    // one track per sample, or one per condition (mean of its replicates)
    const allShown = doneSamples.filter((s) => !rna.hiddenSamples.includes(s.id));
    const nShown = allShown.length;
    const shown = rna.covCollapsed ? [] : allShown;
    const groups: { s: Sample; members: Sample[]; label: string }[] = [];
    if (rna.groupTracks) {
      for (const s of shown) {
        const g = groups.find((x) => x.s.condition === s.condition);
        if (g) g.members.push(s);
        else groups.push({ s, members: [s], label: '' });
      }
      for (const g of groups) g.label = g.members.length > 1 ? `${g.s.condition}  ·  mean of ${g.members.length} samples` : `${g.s.name}  ·  ${g.s.condition}`;
    } else for (const s of shown) groups.push({ s, members: [s], label: `${s.name}  ·  ${s.condition}` });
    const readsRows =
      rna.expanded !== null && span <= READS_MAX_SPAN && cov.reads && cov.reads.sample === rna.expanded && cov.reads.record === app.record
        ? packReads(cov.reads.list, ppb)
        : [];
    const readRowH = ppb >= 2 ? 8 : 5;
    const readsH = readsRows.length ? readsRows.length * readRowH + 8 : 0;
    {
      // compact layout when the panel is short: thinner frames, DNA and GC rows
      const lettersMode = ppb >= LETTERS_PPB && app.settings.showSequence;
      const aaMode = ppb * 3 >= AA_CODON_PX;
      const full = RULER_H + (showGc ? 64 : 0) + (showSkew ? 44 : 0) + (showGcFrame ? 70 : 0) + 6 + (showFrames ? 6 * 19 : 0) + 42 + 22 + (fwd.lanes + rev.lanes) * MIN_LANE_H + readsH + groups.length * 40;
      const tight = full > host.clientHeight;
      FRAME_H = tight && !aaMode ? 11 : 19;
      SEQ_H = tight && !lettersMode ? 24 : 42;
      GC_H = tight ? 48 : 64;
      SKEW_H = tight ? 34 : 44;
      GCF_H = tight ? 52 : 70;
    }
    const gcBlock = (showGc ? GC_H : 0) + (showSkew ? SKEW_H : 0) + (showGcFrame ? GCF_H : 0);
    {
      // fit the sample tracks in the panel when possible (26–60 px each)
      const others = RULER_H + gcBlock + 6 + (showFrames ? 6 * FRAME_H : 0) + SEQ_H + 22 + (fwd.lanes + rev.lanes) * MIN_LANE_H + readsH + userH;
      COV_H = groups.length ? Math.max(26, Math.min(60, Math.floor((host.clientHeight - others) / groups.length))) : 60;
    }
    let rnaH = nShown ? COV_HEAD_H + readsH : 0;
    for (const _ of groups) rnaH += COV_H;

    // vertical layout, fitted to the panel height when possible
    const fixed = RULER_H + gcBlock + 6 + (app.primerMarks ? 22 : 0) + (showFrames ? 6 * FRAME_H : 0) + SEQ_H + 10 + rnaH + userH;
    const avail = host.clientHeight;
    const lanes = fwd.lanes + rev.lanes;
    laneH = Math.max(MIN_LANE_H, Math.min(LANE_H, Math.floor((avail - fixed) / lanes)));
    const glyphH = Math.round(laneH * 0.62);

    let y = 0;
    const rulerY = y; y += RULER_H;
    const gcY = y; if (showGc) y += GC_H;
    const skewY = y; if (showSkew) y += SKEW_H;
    const gfY = y; if (showGcFrame) y += GCF_H;
    y += 6;
    const marks = app.primerMarks && app.primerMarks.record === app.record ? app.primerMarks : null;
    const primerY = y; if (marks) y += 22;
    const fwdY = y; y += fwd.lanes * laneH;
    const framesFwdY = y; if (showFrames) y += 3 * FRAME_H;
    const seqY = y; y += SEQ_H;
    const framesRevY = y; if (showFrames) y += 3 * FRAME_H;
    const revY = y; y += rev.lanes * laneH;
    // user tracks (BED, bedGraph, WIG, VCF), right under the genes
    userRows = [];
    if (visTracks.length) {
      y += 6;
      for (const t of visTracks) {
        userRows.push({ t, y, h: USER_H[t.kind] });
        y += USER_H[t.kind];
      }
    }
    covTracks = [];
    covHead = nShown ? { y: y + 4, n: nShown } : null;
    if (nShown) y += COV_HEAD_H;
    if (groups.length) {
      for (const gr of groups) {
        const s = gr.s;
        const mine = gr.members.some((m) => m.id === rna.expanded);
        const t: CovTrack = { s, members: gr.members, label: gr.label, y, readsY: y + COV_H, rowH: readRowH, rows: mine ? readsRows : [] };
        covTracks.push(t);
        y += COV_H + (t.rows.length ? t.rows.length * readRowH + 8 : 0);
      }
    }
    y += 10;
    const H = Math.max(y, avail);
    const contentEnd = y;
    if (H !== height) height = H;

    const dpr = exportScale || window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(width * dpr) || canvas.height !== Math.round(H * dpr)) {
      canvas.width = Math.round(width * dpr);
      canvas.height = Math.round(H * dpr);
      canvas.style.width = `${width}px`;
      canvas.style.height = `${H}px`;
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, H);
    ctx.fillStyle = P.bg;
    ctx.fillRect(0, 0, width, H);
    ctx.textBaseline = 'middle';

    // selected region band (behind everything)
    const region = app.region && app.region.record === app.record ? app.region : null;
    if (region) {
      const a = X(region.start), b = X(region.end);
      ctx.fillStyle = P.accent;
      ctx.globalAlpha = 0.1;
      ctx.fillRect(a, RULER_H, Math.max(1, b - a), H - RULER_H);
      ctx.globalAlpha = 0.7;
      ctx.fillRect(a, RULER_H, Math.max(1, b - a), 3);
      ctx.globalAlpha = 1;
    }

    drawRuler(ctx, P, rulerY, span);
    if (showGc) drawGc(ctx, P, gcY);
    if (showSkew) drawSkew(ctx, P, skewY);
    if (showGcFrame) drawGcFrame(ctx, P, gfY, seqReady);

    if (showFrames) {
      const cds = vis.filter((f) => f.kind === 'CDS');
      drawFrames(ctx, P, framesFwdY, false, seqReady, ppb, rec.length, cds);
      drawFrames(ctx, P, framesRevY, true, seqReady, ppb, rec.length, cds);
    }

    drawSequence(ctx, P, seqY, seqReady, ppb, hasSeq);
    // unannotated transcripts found in the Unannotated transcripts tab
    if (rna.novel && rna.showNovel) {
      const mid = seqY + SEQ_H / 2;
      for (const r of rna.novel.regions) {
        if (r.record !== app.record || r.end < app.start || r.start > app.end) continue;
        const x0 = X(r.start), x1 = X(r.end);
        const y0 = r.strand < 0 ? mid + 5 : mid - 9;
        ctx.fillStyle = '#7c5cc4';
        ctx.globalAlpha = 0.8;
        ctx.fillRect(x0, y0, Math.max(2, x1 - x0), 4);
        ctx.globalAlpha = 1;
        if (x1 - x0 > 8 && x1 < width - 80) {
          ctx.font = `600 10px ${sans}`;
          ctx.fillStyle = '#7c5cc4';
          ctx.fillText(r.class === 'antisense' ? 'antisense RNA?' : r.class === 'intergenic' ? 'new RNA?' : 'UTR?', x1 + 4, y0 + 2);
        }
      }
    }
    if (framesHint) centeredNote(ctx, P, `Stop codons and six-frame translation below ${bp(SEQ_MAX_SPAN)}: zoom in`, seqY + SEQ_H / 2);

    // ---- features ----
    hits = [];
    for (const p of fwd.placed) {
      const cy = fwdY + (fwd.lanes - 1 - p.lane) * laneH + laneH / 2;
      drawFeature(ctx, P, p, cy, glyphH, rec.length);
    }
    for (const p of rev.placed) {
      const cy = revY + p.lane * laneH + laneH / 2;
      drawFeature(ctx, P, p, cy, glyphH, rec.length);
    }
    const predictions = currentPredictions();
    if (predictions && app.settings.showPredictions && bpPerPx() < 400) {
      const yPlus = fwdY + (fwd.lanes - 1) * laneH + laneH / 2;
      const yMinus = revY + laneH / 2;
      drawPredictions(ctx, P, yPlus, yMinus, glyphH, predictions);
    }
    if (covHead && !exportScale) drawCovHead(ctx, P, covHead);
    if (covTracks.length) drawCoverage(ctx, P, ppb);
    if (userRows.length) drawUserTracks(ctx, P);
    if (!exportScale) queueMicrotask(updateBelow);
    // when the view is scrolled down to the RNA-seq tracks, keep a ruler at the top
    if (!exportScale && host && host.scrollTop > rulerY + RULER_H) {
      const yy = host.scrollTop;
      drawRuler(ctx, P, yy, span);
      ctx.fillStyle = 'rgba(0,0,0,0.18)';
      ctx.fillRect(0, yy + RULER_H, width, 2);
    }
    // empty space under the genes: say what can go there
    if (!exportScale && !covTracks.length && !userRows.length && H - contentEnd > 110) {
      const cy = contentEnd + (H - contentEnd) / 2;
      ctx.textAlign = 'center';
      ctx.fillStyle = P.muted;
      ctx.globalAlpha = 0.75;
      ctx.font = `600 14px ${sans}`;
      ctx.fillText('RNA-seq coverage and your own tracks are drawn here', width / 2, cy - 10);
      ctx.font = `13px ${sans}`;
      ctx.fillText('Add BAM files in the Samples tab (left), or drag a BED, bedGraph, WIG or VCF file onto the window', width / 2, cy + 12);
      ctx.globalAlpha = 1;
      ctx.textAlign = 'left';
    }
    if (marks) drawPrimers(ctx, P, primerY, marks.items);

    const sel = hits.find((h) => h.f.id === app.selected);
    if (sel) {
      ctx.strokeStyle = P.accent;
      ctx.lineWidth = 2;
      roundRect(ctx, sel.x0 - 2.5, sel.y0 - 2.5, sel.x1 - sel.x0 + 5, sel.y1 - sel.y0 + 5, 4);
      ctx.stroke();
      ctx.lineWidth = 1;
    }

    // hover line
    if (app.hoverPos !== null && dragMode === 'none') {
      const hx = X(Math.floor(app.hoverPos) + (ppb > 4 ? 0.5 : 0));
      ctx.strokeStyle = P.faint;
      ctx.setLineDash([2, 3]);
      ctx.beginPath();
      ctx.moveTo(Math.round(hx) + 0.5, RULER_H);
      ctx.lineTo(Math.round(hx) + 0.5, H);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // window shown by the sequence pane
    if (app.settings.showSeqPane && app.lensSpan > 0) {
      const a = X(app.lensCenter - app.lensSpan / 2), b = X(app.lensCenter + app.lensSpan / 2);
      if (b > 0 && a < width && b - a < width * 0.92) {
        const w = Math.max(3, b - a);
        const x = w === 3 ? (a + b) / 2 - 1.5 : a;
        ctx.fillStyle = P.accent;
        ctx.globalAlpha = 0.09;
        ctx.fillRect(x, RULER_H, w, H - RULER_H);
        // handle to drag the window along the genome
        const hw = Math.max(w, LENS_GRIP_MIN), hx = x + w / 2 - hw / 2;
        ctx.globalAlpha = dragMode === 'lens' || lensHover ? 1 : 0.75;
        ctx.beginPath();
        ctx.roundRect(hx, RULER_H, hw, LENS_GRIP_H, [0, 0, 4, 4]);
        ctx.fill();
        ctx.fillStyle = P.dark ? '#10201f' : '#ffffff';
        for (const dx of [-4, 0, 4]) ctx.fillRect(Math.round(hx + hw / 2 + dx), RULER_H + 3, 1.5, LENS_GRIP_H - 6);
        ctx.fillStyle = P.accent;
        ctx.globalAlpha = 0.8;
        ctx.strokeStyle = P.accent;
        ctx.lineWidth = 1;
        ctx.setLineDash([4, 3]);
        ctx.strokeRect(Math.round(x) + 0.5, RULER_H + 0.5, Math.round(w) - 1, H - RULER_H - 1);
        ctx.setLineDash([]);
        ctx.globalAlpha = 1;
      }
    }

    // band while dragging a region
    if (dragMode === 'zoom' || dragMode === 'select') {
      const a = Math.min(dragX0, dragX1), b = Math.max(dragX0, dragX1);
      ctx.fillStyle = P.accent;
      ctx.globalAlpha = 0.14;
      ctx.fillRect(a, 0, b - a, H);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = P.accent;
      ctx.strokeRect(a + 0.5, 0.5, Math.max(1, b - a - 1), H - 1);
      ctx.font = `600 12px ${sans}`;
      ctx.fillStyle = P.accent;
      const len = Math.round(posAt(b)) - Math.round(posAt(a));
      ctx.fillText(`${dragMode === 'zoom' ? 'Zoom to' : 'Select'} ${num(len)} bp`, a + 6, RULER_H + 12);
    }
  }

  function drawCovHead(ctx: CanvasRenderingContext2D, P: Pal, h: { y: number; n: number }) {
    ctx.fillStyle = P.dark ? 'rgba(255,255,255,0.05)' : 'rgba(0,0,0,0.04)';
    ctx.fillRect(0, h.y, width, COV_HEAD_H - 6);
    ctx.font = `600 12px ${sans}`;
    ctx.fillStyle = P.ink;
    ctx.textBaseline = 'middle';
    const open = !rna.covCollapsed;
    const txt = `${open ? '▾' : '▸'}  RNA-seq coverage · ${h.n} ${h.n === 1 ? 'sample' : 'samples'}`;
    ctx.fillText(txt, 8, h.y + (COV_HEAD_H - 6) / 2 + 0.5);
    const tw = ctx.measureText(txt).width;
    ctx.font = `12px ${sans}`;
    ctx.fillStyle = P.muted;
    ctx.fillText(open ? 'click here to fold the tracks and give the space to the genes' : 'folded: click here to show the tracks', 8 + tw + 12, h.y + (COV_HEAD_H - 6) / 2 + 0.5);
  }

  function drawCoverage(ctx: CanvasRenderingContext2D, P: Pal, ppb: number) {
    // shared scale across samples so they compare at a glance; linear scale is
    // clipped near the 90th percentile so rRNA peaks do not flatten every gene
    const visibleVals: number[] = [];
    let max = 0;
    const series: { t: CovTrack; plus: number[]; minus: number[]; x: (i: number) => number; n: number }[] = [];
    for (const t of covTracks) {
      const c = t.members.map((m) => cov.cov.get(m.id)).find((x) => x && x.record === app.record);
      if (!c) {
        series.push({ t, plus: [], minus: [], x: () => 0, n: 0 });
        continue;
      }
      const n = c.forward.length;
      const plus: number[] = new Array(n);
      const minus: number[] = new Array(n);
      for (let i = 0; i < n; i++) {
        const [p, m] = trackValue(t, i) ?? [0, 0];
        plus[i] = p;
        minus[i] = m;
        const bs = c.start + ((c.end - c.start) * i) / n;
        if (bs + (c.end - c.start) / n >= app.start && bs <= app.end) {
          max = Math.max(max, plus[i], minus[i]);
          visibleVals.push(plus[i], minus[i]);
        }
      }
      const x = (i: number) => X(c.start + ((c.end - c.start) * i) / n);
      series.push({ t, plus, minus, x, n });
    }
    const log = rna.scale === 'log';
    if (!log && visibleVals.length > 20) {
      visibleVals.sort((a, b) => a - b);
      const p90 = visibleVals[Math.floor(visibleVals.length * 0.9)];
      covMax = Math.max(p90 * 1.25, max / 100, 1e-9);
      if (covMax > max) covMax = max;
    } else covMax = max || 1;
    const scaleOf = (v: number) => (log ? Math.log10(1 + v) / Math.log10(1 + covMax) : v / covMax);
    for (const { t, plus, minus, x, n } of series) {
      const color = conditionColor(t.s.condition);
      const stranded = libraryOf(t.s) !== 'unstranded';
      const compact = COV_H < 44;
      const top = t.y + (compact ? 3 : 16), h = COV_H - (compact ? 6 : 22);
      const mid = stranded ? top + h / 2 : top + h;
      const half = stranded ? h / 2 : h;
      // baseline
      ctx.strokeStyle = P.line;
      ctx.beginPath();
      ctx.moveTo(0, Math.round(mid) + 0.5);
      ctx.lineTo(width, Math.round(mid) + 0.5);
      ctx.stroke();
      if (n) {
        const area = (vals: number[], dir: 1 | -1, alpha: number) => {
          ctx.beginPath();
          ctx.moveTo(x(0), mid);
          for (let i = 0; i < n; i++) {
            const v = Math.min(1, scaleOf(vals[i])) * half;
            ctx.lineTo(x(i), mid - dir * v);
            ctx.lineTo(x(i + 1), mid - dir * v);
          }
          ctx.lineTo(x(n), mid);
          ctx.closePath();
          ctx.fillStyle = color;
          ctx.globalAlpha = alpha;
          ctx.fill();
          ctx.globalAlpha = 1;
          // values above the scale: dark cap at the top
          ctx.fillStyle = P.ink;
          for (let i = 0; i < n; i++) {
            if (vals[i] > covMax * 1.0001) ctx.fillRect(x(i), mid - dir * half - (dir > 0 ? 0 : 2), Math.max(1, x(i + 1) - x(i)), 2);
          }
        };
        area(plus, 1, 0.85);
        if (stranded) area(minus, -1, 0.45);
      }
      // label chip
      ctx.font = `600 11.5px ${sans}`;
      const label = t.label;
      const tw = ctx.measureText(label).width;
      ctx.fillStyle = P.bg;
      ctx.globalAlpha = 0.85;
      ctx.fillRect(4, t.y + 1, tw + 22, 14);
      ctx.globalAlpha = 1;
      ctx.fillStyle = color;
      ctx.beginPath();
      ctx.arc(11, t.y + 8, 4, 0, Math.PI * 2);
      ctx.fill();
      ctx.fillStyle = P.ink;
      ctx.fillText(label, 19, t.y + 8.5);
      if (stranded) {
        ctx.fillStyle = P.faint;
        ctx.font = `11px ${sans}`;
        ctx.fillText('+', 6, top + 6);
        ctx.fillText('−', 6, top + h - 5);
      }
      if (t.rows.length) drawReads(ctx, P, t, ppb);
    }
    // scale, once, on the first track
    const unit = rna.normalize ? ' per million reads' : ' reads';
    ctx.font = `11px ${sans}`;
    const scaleTxt = `${log ? 'log scale' : 'scale'} 0–${fmtDepth(covMax)}${unit}${!log && covMax < max ? ' (peaks cut)' : ''}`;
    const sw = ctx.measureText(scaleTxt).width;
    ctx.fillStyle = P.bg;
    ctx.globalAlpha = 0.85;
    ctx.fillRect(width - sw - 12, covTracks[0].y - 1, sw + 10, 13);
    ctx.globalAlpha = 1;
    ctx.fillStyle = P.muted;
    ctx.textAlign = 'right';
    ctx.fillText(scaleTxt, width - 6, covTracks[0].y + 8.5);
    ctx.textAlign = 'left';
  }

  function drawPrimers(ctx: CanvasRenderingContext2D, P: Pal, y: number, items: { start: number; end: number; strand: number; label: string }[]) {
    const cy = y + 10;
    const f = items.find((i) => i.label === 'F'), r = items.find((i) => i.label === 'R');
    if (f && r) {
      // amplicon
      ctx.fillStyle = P.accent;
      ctx.globalAlpha = 0.12;
      ctx.fillRect(X(f.start), y + 2, X(r.end) - X(f.start), 16);
      ctx.globalAlpha = 0.6;
      ctx.fillRect(X(f.end), cy - 0.5, Math.max(0, X(r.start) - X(f.end)), 1);
      ctx.globalAlpha = 1;
      ctx.font = `600 11px ${sans}`;
      ctx.fillStyle = P.accent;
      const label = `product ${num(r.end - f.start)} bp`;
      const tw = ctx.measureText(label).width;
      // beside the arrows when it does not fit between them
      const inside = items.length === 2 && X(r.start) - X(f.end) > tw + 24;
      const mid = inside ? (X(f.start) + X(r.end)) / 2 : X(r.end) + tw / 2 + 12;
      ctx.fillStyle = P.bg;
      ctx.fillRect(mid - tw / 2 - 4, cy - 7, tw + 8, 14);
      ctx.fillStyle = P.accent;
      ctx.textAlign = 'center';
      ctx.fillText(label, mid, cy + 0.5);
      ctx.textAlign = 'left';
    }
    for (const it of items) {
      const a = X(it.start), b = Math.max(X(it.end), a + 3);
      const head = Math.min(6, (b - a) / 2);
      ctx.beginPath();
      if (it.strand > 0) {
        ctx.moveTo(a, cy - 5);
        ctx.lineTo(b - head, cy - 5);
        ctx.lineTo(b, cy);
        ctx.lineTo(b - head, cy + 5);
        ctx.lineTo(a, cy + 5);
      } else {
        ctx.moveTo(b, cy - 5);
        ctx.lineTo(a + head, cy - 5);
        ctx.lineTo(a, cy);
        ctx.lineTo(a + head, cy + 5);
        ctx.lineTo(b, cy + 5);
      }
      ctx.closePath();
      ctx.fillStyle = P.accent;
      ctx.fill();
      if (b - a > 14) {
        ctx.fillStyle = '#fff';
        ctx.font = `700 10px ${sans}`;
        ctx.textAlign = 'center';
        ctx.fillText(it.label, (a + b) / 2, cy + 0.5);
        ctx.textAlign = 'left';
      }
    }
  }

  function fmtDepth(v: number): string {
    if (v >= 100) return Math.round(v).toLocaleString('en-US');
    return v.toLocaleString('en-US', { maximumFractionDigits: v >= 10 ? 1 : 2 });
  }

  function drawReads(ctx: CanvasRenderingContext2D, P: Pal, t: CovTrack, ppb: number) {
    const lib = libraryOf(t.s);
    const plusColor = '#4F7FCB', minusColor = '#CC6A4E';
    const hgt = t.rowH - 2;
    t.rows.forEach((row, ri) => {
      const y0 = t.readsY + ri * t.rowH + 2;
      for (const r of row) {
        // colour = transcript strand for stranded libraries, read strand otherwise
        const tplus = lib === 'reverse' ? r.st < 0 : r.st > 0;
        ctx.fillStyle = tplus ? plusColor : minusColor;
        ctx.globalAlpha = r.multi || r.mq < 10 ? 0.35 : 0.8;
        for (let i = 0; i < r.b.length; i++) {
          const [s, e] = r.b[i];
          const a = X(s), b = X(e);
          ctx.fillRect(a, y0, Math.max(1, b - a), hgt);
          if (i > 0) {
            const pe = X(r.b[i - 1][1]);
            ctx.fillRect(pe, y0 + hgt / 2, a - pe, 1);
          }
        }
        ctx.globalAlpha = 1;
        if (r.del) {
          ctx.fillStyle = P.ink;
          for (const [s, e] of r.del) ctx.fillRect(X(s), y0 + hgt / 2 - 0.5, Math.max(1, X(e) - X(s)), 1);
        }
        if (ppb >= 0.3 && r.mm) {
          for (const [p, base] of r.mm) {
            ctx.fillStyle = BASE_COLORS[base] ?? P.ink;
            ctx.fillRect(X(p), y0, Math.max(1.5, ppb), hgt);
          }
        }
        if (r.ins) {
          ctx.fillStyle = '#8B55C9';
          for (const p of r.ins) ctx.fillRect(X(p) - 1, y0 - 1, 2, hgt + 2);
        }
      }
    });
    if (cov.reads && cov.reads.total > cov.reads.list.length) {
      ctx.font = `11px ${sans}`;
      ctx.fillStyle = P.muted;
      ctx.textAlign = 'right';
      ctx.fillText(`showing ${num(cov.reads.list.length)} of ${num(cov.reads.total)} reads`, width - 6, t.readsY + t.rows.length * t.rowH + 4);
      ctx.textAlign = 'left';
    }
  }

  function centeredNote(ctx: CanvasRenderingContext2D, P: Pal, msg: string, y: number) {
    ctx.font = `12px ${sans}`;
    const tw = ctx.measureText(msg).width;
    ctx.fillStyle = P.bg;
    ctx.fillRect(width / 2 - tw / 2 - 10, y - 9, tw + 20, 18);
    ctx.fillStyle = P.muted;
    ctx.textAlign = 'center';
    ctx.fillText(msg, width / 2, y + 0.5);
    ctx.textAlign = 'left';
  }

  function niceStep(raw: number): number {
    const p = Math.pow(10, Math.floor(Math.log10(Math.max(raw, 1))));
    for (const m of [1, 2, 5, 10]) if (m * p >= raw) return m * p;
    return 10 * p;
  }

  function drawRuler(ctx: CanvasRenderingContext2D, P: Pal, y: number, span: number) {
    ctx.fillStyle = P.band;
    ctx.fillRect(0, y, width, RULER_H);
    ctx.strokeStyle = P.line;
    ctx.beginPath();
    ctx.moveTo(0, y + RULER_H - 0.5);
    ctx.lineTo(width, y + RULER_H - 0.5);
    ctx.stroke();
    const step = niceStep((span / width) * 110);
    const minor = step / (String(step).startsWith('2') ? 4 : 5);
    const ppb = width / span;
    const centre = ppb > 4 ? 0.5 : 0;
    ctx.strokeStyle = P.faint;
    ctx.beginPath();
    for (let p = Math.ceil((app.start + 1) / minor) * minor; p <= app.end; p += minor) {
      const x = Math.round(X(p - 1 + centre)) + 0.5;
      ctx.moveTo(x, y + RULER_H - 5);
      ctx.lineTo(x, y + RULER_H);
    }
    ctx.stroke();
    ctx.strokeStyle = P.muted;
    ctx.fillStyle = P.ink;
    ctx.font = `12px ${sans}`;
    ctx.textAlign = 'center';
    ctx.beginPath();
    for (let p = Math.ceil((app.start + 1) / step) * step; p <= app.end; p += step) {
      const x = Math.round(X(p - 1 + centre)) + 0.5;
      ctx.moveTo(x, y + RULER_H - 10);
      ctx.lineTo(x, y + RULER_H);
      const label = tickLabel(p, step);
      const half = ctx.measureText(label).width / 2 + 3;
      ctx.fillText(label, Math.min(Math.max(x, half), width - half), y + 11);
    }
    ctx.stroke();
    ctx.textAlign = 'left';
  }

  /** Moving average over k neighbours on each side; negative values are missing. */
  function smooth(v: number[], k: number): number[] {
    if (k < 1) return v;
    const out = new Array(v.length).fill(-1);
    for (let i = 0; i < v.length; i++) {
      let s = 0, n = 0;
      for (let j = Math.max(0, i - k); j <= Math.min(v.length - 1, i + k); j++)
        if (v[j] >= 0) {
          s += v[j];
          n++;
        }
      if (n) out[i] = s / n;
    }
    return out;
  }
  /** neighbours averaged on each side, so the window is about 1/40 of the view */
  function gcSmoothK(n: number) {
    return Math.max(1, Math.round(n / 80));
  }
  function trackLabel(ctx: CanvasRenderingContext2D, P: Pal, text: string, y: number) {
    ctx.font = `11px ${sans}`;
    const tw = ctx.measureText(text).width;
    ctx.fillStyle = P.bg;
    ctx.globalAlpha = 0.85;
    ctx.fillRect(4, y - 7, tw + 8, 14);
    ctx.globalAlpha = 1;
    ctx.fillStyle = P.muted;
    ctx.fillText(text, 8, y);
  }

  function drawGc(ctx: CanvasRenderingContext2D, P: Pal, y: number) {
    const gc = data.gc;
    const top = y + 15, h = GC_H - 19;
    if (!gc || gc.record !== app.record) return;
    const k = gcSmoothK(gc.gc.length);
    const sm = smooth(gc.gc, k);
    const vals = sm.filter((v) => v >= 0);
    if (!vals.length) return;
    let lo = Math.min(...vals, gc.mean), hi = Math.max(...vals, gc.mean);
    const padv = Math.max(0.02, (hi - lo) * 0.12);
    lo = Math.max(0, lo - padv);
    hi = Math.min(1, hi + padv);
    const Y = (v: number) => top + h - ((v - lo) / (hi - lo)) * h;
    const n = sm.length;
    const bx = (i: number) => X(gc.start + ((gc.end - gc.start) * (i + 0.5)) / n);
    const ym = Math.round(Y(gc.mean)) + 0.5;
    // area above/below the genome average
    ctx.beginPath();
    let started = false;
    for (let i = 0; i < n; i++) {
      if (sm[i] < 0) continue;
      if (!started) {
        ctx.moveTo(bx(i), ym);
        started = true;
      }
      ctx.lineTo(bx(i), Y(sm[i]));
    }
    ctx.lineTo(bx(n - 1), ym);
    ctx.closePath();
    ctx.fillStyle = P.gc;
    ctx.globalAlpha = 0.14;
    ctx.fill();
    ctx.globalAlpha = 1;
    ctx.strokeStyle = P.faint;
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(0, ym);
    ctx.lineTo(width, ym);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.beginPath();
    started = false;
    for (let i = 0; i < n; i++) {
      if (sm[i] < 0) continue;
      if (!started) {
        ctx.moveTo(bx(i), Y(sm[i]));
        started = true;
      } else ctx.lineTo(bx(i), Y(sm[i]));
    }
    ctx.strokeStyle = P.gc;
    ctx.lineWidth = 1.5;
    ctx.stroke();
    ctx.lineWidth = 1;
    const win = ((gc.end - gc.start) / n) * (2 * k + 1);
    trackLabel(ctx, P, `GC content · average ${(gc.mean * 100).toLocaleString('en-US', { maximumFractionDigits: 1 })}% · window ${bp(Math.round(win))} · range ${Math.round(lo * 100)}–${Math.round(hi * 100)}%`, y + 7);
  }

  function drawSkew(ctx: CanvasRenderingContext2D, P: Pal, y: number) {
    const gc = data.gc;
    if (!gc || gc.record !== app.record || !gc.skew.length) return;
    const top = y + 14, h = SKEW_H - 17;
    const mid = top + h / 2;
    const k = gcSmoothK(gc.skew.length);
    const raw = gc.skew.map((v, i) => (gc.gc[i] < 0 ? NaN : v));
    const sm = raw.map((_, i) => {
      let s = 0, n = 0;
      for (let j = Math.max(0, i - k); j <= Math.min(raw.length - 1, i + k); j++)
        if (!isNaN(raw[j])) {
          s += raw[j];
          n++;
        }
      return n ? s / n : 0;
    });
    const m = Math.max(0.02, ...sm.map(Math.abs));
    const n = sm.length;
    const bx = (i: number) => X(gc.start + ((gc.end - gc.start) * (i + 0.5)) / n);
    ctx.strokeStyle = P.line;
    ctx.beginPath();
    ctx.moveTo(0, Math.round(mid) + 0.5);
    ctx.lineTo(width, Math.round(mid) + 0.5);
    ctx.stroke();
    for (const sign of [1, -1]) {
      ctx.beginPath();
      ctx.moveTo(bx(0), mid);
      for (let i = 0; i < n; i++) ctx.lineTo(bx(i), mid - (Math.max(0, sign * sm[i]) * sign * (h / 2)) / m);
      ctx.lineTo(bx(n - 1), mid);
      ctx.closePath();
      ctx.fillStyle = sign > 0 ? '#2e9d5b' : '#c2417a';
      ctx.globalAlpha = 0.55;
      ctx.fill();
      ctx.globalAlpha = 1;
    }
    trackLabel(ctx, P, `GC skew (G−C)/(G+C) · ±${m.toLocaleString('en-US', { maximumFractionDigits: 2 })}`, y + 7);
  }

  const FRAME_COLORS = ['#d64b3a', '#2f8f4e', '#2f73c0'];
  /** Artemis-style GC frame plot: GC at the third position of codons in the three forward frames. */
  function drawGcFrame(ctx: CanvasRenderingContext2D, P: Pal, y: number, ready: boolean) {
    const top = y + 14, h = GCF_H - 18;
    if (!ready) {
      trackLabel(ctx, P, 'GC frame plot · loading sequence…', y + 9);
      return;
    }
    const seq = data.seq, off = data.seqStart;
    const span = app.end - app.start;
    const win = Math.max(120, Math.round(span / 60 / 3) * 3);
    // prefix sums of G/C and of all bases at each position class (pos % 3)
    const L = seq.length;
    const gcS = [new Int32Array(L + 1), new Int32Array(L + 1), new Int32Array(L + 1)];
    const allS = [new Int32Array(L + 1), new Int32Array(L + 1), new Int32Array(L + 1)];
    for (let i = 0; i < L; i++) {
      const c = (off + i) % 3;
      const b = seq.charCodeAt(i);
      const isGC = b === 71 || b === 67 ? 1 : 0;
      const isB = b === 65 || b === 84 || isGC ? 1 : 0;
      for (let f = 0; f < 3; f++) {
        gcS[f][i + 1] = gcS[f][i] + (f === c ? isGC : 0);
        allS[f][i + 1] = allS[f][i] + (f === c ? isB : 0);
      }
    }
    const steps = Math.max(40, Math.floor(width / 3));
    const series: number[][] = [[], [], []];
    const xs: number[] = [];
    for (let k = 0; k <= steps; k++) {
      const pos = app.start + (span * k) / steps;
      const a = Math.max(0, Math.floor(pos - win / 2 - off)), b = Math.min(L, Math.floor(pos + win / 2 - off));
      xs.push(X(pos));
      for (let fr = 0; fr < 3; fr++) {
        // frame fr = codons starting at pos % 3 == fr; their third base is at (fr + 2) % 3
        const c = (fr + 2) % 3;
        const tot = allS[c][b] - allS[c][a];
        series[fr].push(tot > 5 ? (gcS[c][b] - gcS[c][a]) / tot : NaN);
      }
    }
    const all = series.flat().filter((v) => !isNaN(v));
    if (!all.length) return;
    const lo = Math.max(0, Math.min(...all) - 0.03), hi = Math.min(1, Math.max(...all) + 0.03);
    const Y = (v: number) => top + h - ((v - lo) / (hi - lo || 1)) * h;
    for (let fr = 0; fr < 3; fr++) {
      ctx.beginPath();
      let st = false;
      series[fr].forEach((v, k) => {
        if (isNaN(v)) return;
        if (!st) {
          ctx.moveTo(xs[k], Y(v));
          st = true;
        } else ctx.lineTo(xs[k], Y(v));
      });
      ctx.strokeStyle = FRAME_COLORS[fr];
      ctx.lineWidth = 1.4;
      ctx.stroke();
    }
    ctx.lineWidth = 1;
    trackLabel(ctx, P, `GC frame plot · GC at codon position 3 · window ${bp(win)}`, y + 7);
    ctx.font = `600 11px ${sans}`;
    let lx = width - 120;
    for (let fr = 0; fr < 3; fr++) {
      ctx.fillStyle = FRAME_COLORS[fr];
      ctx.fillText(`+${fr + 1}`, lx, y + 7);
      lx += 28;
    }
  }

  function drawFrames(ctx: CanvasRenderingContext2D, P: Pal, y: number, reverse: boolean, ready: boolean, ppb: number, recLen: number, cds: FeatureLite[]) {
    for (let i = 0; i < 3; i++) {
      ctx.fillStyle = i % 2 === 0 ? P.band : P.bg;
      ctx.fillRect(0, y + i * FRAME_H, width, FRAME_H);
    }
    // CDS drawn on their reading frame, as in Artemis
    const bands: { a: number; b: number; frame: number; f: FeatureLite }[] = [];
    for (const f of cds) {
      if (f.wraps) continue;
      if ((f.strand < 0) !== reverse) continue;
      for (const s of cdsFrames(f, recLen)) {
        if (s.frame < 3 === reverse) continue;
        bands.push({ a: s.s, b: s.e, frame: s.frame, f });
      }
    }
    for (const bd of bands) {
      const row = reverse ? bd.frame - 3 : bd.frame;
      const color = kindStyle('CDS').fill;
      const x0 = X(bd.a), x1 = X(bd.b);
      const selected = bd.f.id === app.selected;
      ctx.fillStyle = color;
      ctx.globalAlpha = selected ? 0.34 : 0.16;
      ctx.fillRect(x0, y + row * FRAME_H, Math.max(1, x1 - x0), FRAME_H);
      ctx.globalAlpha = selected ? 1 : 0.55;
      ctx.fillRect(x0, y + row * FRAME_H, Math.max(1, x1 - x0), 1.5);
      ctx.fillRect(x0, y + (row + 1) * FRAME_H - 1.5, Math.max(1, x1 - x0), 1.5);
      ctx.globalAlpha = 1;
    }
    if (ready && data.marks) {
      const code = codeById(app.settings.geneticCode);
      const codonPx = ppb * 3;
      const lettersMode = codonPx >= AA_CODON_PX;
      for (let i = 0; i < 3; i++) {
        const frame = reverse ? 3 + i : i;
        const rowY = y + i * FRAME_H;
        if (lettersMode) {
          const fs = Math.min(13, Math.max(8.5, codonPx * 0.62));
          const inBand = (pos: number) => bands.some((bd) => bd.frame === frame && pos >= bd.a && pos + 3 <= bd.b);
          ctx.textAlign = 'center';
          const first = Math.floor(app.start) - 3;
          for (let pos = first; pos < app.end + 3; pos++) {
            const f = reverse ? reverseFrame(pos, recLen) : forwardFrame(pos);
            if (f !== frame) continue;
            const aa = aaAt(data.seq, data.seqStart, pos, reverse, code);
            if (!aa) continue;
            const x0 = X(pos), x1 = X(pos + 3);
            const coding = inBand(pos);
            if (aa === '*') {
              ctx.fillStyle = P.stop;
              ctx.fillRect(x0 + 0.5, rowY + 1, x1 - x0 - 1, FRAME_H - 2);
              ctx.fillStyle = '#fff';
            } else if (aa === 'M') {
              ctx.fillStyle = P.start;
              ctx.globalAlpha = 0.25;
              ctx.fillRect(x0 + 0.5, rowY + 1, x1 - x0 - 1, FRAME_H - 2);
              ctx.globalAlpha = 1;
              ctx.fillStyle = P.ink;
            } else {
              ctx.fillStyle = coding ? P.ink : P.muted;
            }
            ctx.font = `${coding || aa === '*' ? 700 : 400} ${fs}px ${mono}`;
            ctx.fillText(aa, (x0 + x1) / 2, rowY + FRAME_H / 2 + 1);
          }
          ctx.textAlign = 'left';
        } else {
          const stops = data.marks.stops[frame];
          ctx.fillStyle = codonPx >= 2 ? P.stop : P.ink;
          ctx.globalAlpha = codonPx >= 2 ? 1 : Math.min(0.75, Math.max(0.3, codonPx * 0.9));
          const w = Math.max(1, codonPx);
          for (const pos of stops) {
            if (pos + 3 < app.start || pos > app.end) continue;
            ctx.fillRect(Math.floor(X(pos)), rowY + 1, w, FRAME_H - 2);
          }
          ctx.globalAlpha = 1;
          if (ppb > 0.04) {
            ctx.fillStyle = P.start;
            for (const pos of data.marks.starts[frame]) {
              if (pos + 3 < app.start || pos > app.end) continue;
              ctx.fillRect(Math.floor(X(pos)), rowY + FRAME_H - 5, Math.max(1.5, codonPx), 4);
            }
          }
        }
      }
    }
    for (let i = 0; i < 3; i++) {
      const rowY = y + i * FRAME_H;
      ctx.fillStyle = i % 2 === 0 ? P.band : P.bg;
      ctx.fillRect(0, rowY, 22, FRAME_H);
      ctx.fillStyle = P.muted;
      ctx.font = `600 10.5px ${sans}`;
      ctx.fillText(reverse ? `−${i + 1}` : `+${i + 1}`, 4, rowY + FRAME_H / 2 + 1);
    }
  }

  function drawSequence(ctx: CanvasRenderingContext2D, P: Pal, y: number, ready: boolean, ppb: number, hasSeq: boolean) {
    const mid = y + SEQ_H / 2;
    if (ready && ppb >= LETTERS_PPB && app.settings.showSequence) {
      const first = Math.max(Math.floor(app.start), data.seqStart);
      const last = Math.min(Math.ceil(app.end), data.seqStart + data.seq.length);
      const fs = Math.min(15, Math.max(8.5, ppb / 0.62));
      ctx.font = `700 ${fs}px ${mono}`;
      ctx.textAlign = 'center';
      ctx.fillStyle = P.band;
      ctx.fillRect(0, mid - 19, width, 38);
      for (let pos = first; pos < last; pos++) {
        const b = data.seq[pos - data.seqStart];
        const c = complement(b);
        const xc = (X(pos) + X(pos + 1)) / 2;
        ctx.fillStyle = BASE_COLORS[b] ?? P.muted;
        ctx.fillText(b, xc, mid - 9);
        ctx.fillStyle = BASE_COLORS[c] ?? P.muted;
        ctx.globalAlpha = 0.7;
        ctx.fillText(c, xc, mid + 10);
        ctx.globalAlpha = 1;
      }
      ctx.textAlign = 'left';
      ctx.font = `600 10px ${sans}`;
      ctx.fillStyle = P.faint;
      ctx.fillText("5'", 4, mid - 9);
      ctx.fillText("3'", 4, mid + 10);
      ctx.textAlign = 'right';
      ctx.fillText("3'", width - 4, mid - 9);
      ctx.fillText("5'", width - 4, mid + 10);
      ctx.textAlign = 'left';
      return;
    }
    // double-strand spine
    ctx.strokeStyle = hasSeq ? P.muted : P.line;
    ctx.beginPath();
    ctx.moveTo(0, Math.round(mid - 3) + 0.5);
    ctx.lineTo(width, Math.round(mid - 3) + 0.5);
    ctx.moveTo(0, Math.round(mid + 3) + 0.5);
    ctx.lineTo(width, Math.round(mid + 3) + 0.5);
    ctx.stroke();
    if (ready && app.settings.showSequence && ppb >= LETTERS_PPB / 8) {
      centeredNote(ctx, P, `Bases are written below ${num(Math.floor(width / LETTERS_PPB))} bp: zoom in`, mid);
    }
  }

  function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
    ctx.beginPath();
    ctx.roundRect(x, y, Math.max(w, 1), h, Math.min(r, w / 2, h / 2));
  }

  /** Predicted elements next to the gene rows: operon brackets, promoters, RBS, terminators. */
  function drawPredictions(ctx: CanvasRenderingContext2D, P: Pal, yPlus: number, yMinus: number, glyphH: number, d: Predictions) {
    const a = app.start, b = app.end;
    const yOf = (strand: number) => (strand > 0 ? yPlus : yMinus);
    const toward = (strand: number) => (strand > 0 ? 1 : -1); // direction from the gene row toward the DNA
    // operons: a bracket on the outer side of the gene row (away from the DNA)
    ctx.strokeStyle = '#7c5cc4';
    ctx.lineWidth = 2.5;
    for (const o of d.operons) {
      if (o.record !== app.record || o.end < a || o.start > b) continue;
      const y = yOf(o.strand) - toward(o.strand) * (glyphH / 2 + 3);
      const tick = -toward(o.strand) * 4;
      ctx.globalAlpha = o.evidence === 'rna-seq' ? 0.9 : 0.5;
      ctx.beginPath();
      ctx.moveTo(X(o.start), y - tick);
      ctx.lineTo(X(o.start), y);
      ctx.lineTo(X(o.end), y);
      ctx.lineTo(X(o.end), y - tick);
      ctx.stroke();
    }
    // transcript ends read from RNA-seq: a thin line from the genes to where the coverage stops
    ctx.globalAlpha = 0.9;
    ctx.strokeStyle = '#0e7c7b';
    ctx.lineWidth = 2;
    for (const u of d.units ?? []) {
      if (u.record !== app.record || u.txStart === null || u.txEnd === null || u.txEnd < a || u.txStart > b) continue;
      const y = yOf(u.strand);
      for (const [x0, x1, open] of [[u.txStart, u.start, u.strand > 0 ? u.open5 : u.open3], [u.end, u.txEnd, u.strand > 0 ? u.open3 : u.open5]] as [number, number, boolean][]) {
        if (x1 <= x0) continue;
        ctx.setLineDash(open ? [4, 3] : []);
        ctx.beginPath();
        ctx.moveTo(X(x0), y);
        ctx.lineTo(X(x1), y);
        ctx.stroke();
      }
    }
    ctx.setLineDash([]);
    ctx.globalAlpha = 1;
    ctx.lineWidth = 1;
    // promoters: a bent arrow at the -10 box, pointing toward transcription
    for (const pr of d.promoters) {
      if (pr.record !== app.record || pr.box10 < a - 50 || pr.box10 > b + 50) continue;
      const x = X(pr.strand > 0 ? pr.box10 + 6 : pr.box10);
      const y = yOf(pr.strand);
      const dir = pr.strand > 0 ? 1 : -1;
      const hgt = glyphH * 0.9;
      ctx.strokeStyle = '#2e9d5b';
      ctx.fillStyle = '#2e9d5b';
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      const yb = y + (pr.strand > 0 ? glyphH / 2 : -glyphH / 2);
      const yt = yb - (pr.strand > 0 ? hgt : -hgt);
      ctx.moveTo(x, yb);
      ctx.lineTo(x, yt);
      ctx.lineTo(x + dir * 7, yt);
      ctx.stroke();
      ctx.beginPath();
      ctx.moveTo(x + dir * 11, yt);
      ctx.lineTo(x + dir * 6, yt - 3.5);
      ctx.lineTo(x + dir * 6, yt + 3.5);
      ctx.fill();
      ctx.lineWidth = 1;
    }
    // RBS: small orange diamond on the site (strong solid, weak outlined)
    if (bpPerPx() < 60)
      for (const r of d.rbs) {
        if (r.strength === 'none') continue;
        const gn = d.genes[r.gene];
        if (gn.record !== app.record || r.end < a || r.start > b) continue;
        const x = (X(r.start) + X(r.end)) / 2, y = yOf(gn.strand);
        ctx.beginPath();
        ctx.moveTo(x, y - 4);
        ctx.lineTo(x + 4, y);
        ctx.lineTo(x, y + 4);
        ctx.lineTo(x - 4, y);
        ctx.closePath();
        ctx.strokeStyle = '#d9822b';
        ctx.fillStyle = '#d9822b';
        if (r.strength === 'strong') ctx.fill();
        else ctx.stroke();
      }
    // terminators: a lollipop (hairpin) after the gene
    for (const t of d.terminators) {
      if (t.record !== app.record || t.end < a || t.start > b) continue;
      const x = (X(t.start) + X(t.end)) / 2, y = yOf(t.strand);
      const up = t.strand > 0 ? -1 : 1;
      const len = glyphH * 0.9;
      ctx.strokeStyle = '#c0392b';
      ctx.fillStyle = '#c0392b';
      ctx.lineWidth = 1.6;
      ctx.beginPath();
      ctx.moveTo(x, y + (glyphH / 2) * -up);
      ctx.lineTo(x, y + up * (len - glyphH / 2));
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(x, y + up * (len - glyphH / 2 + 3), 3.2, 0, Math.PI * 2);
      ctx.stroke();
      ctx.lineWidth = 1;
    }
  }

  const hitMap = $derived(currentHits()?.byId ?? null);
  function drawFeature(ctx: CanvasRenderingContext2D, P: Pal, p: Placed, cy: number, glyphH: number, recLen: number) {
    const f = p.f;
    const style = kindStyle(f.kind);
    const spans: [number, number, number][] = f.spans ?? [[f.start, f.end, f.strand]];
    const y0 = cy - glyphH / 2;
    const selected = f.id === app.selected;
    const parts = spans
      .map((s) => ({ a: X(s[0]), b: X(s[1]), s }))
      .filter((q) => q.b >= -50 && q.a <= width + 50)
      .sort((q, r) => q.a - r.a);
    if (!parts.length) return;
    if (parts.length > 1) {
      ctx.strokeStyle = style.fill;
      ctx.beginPath();
      for (let i = 1; i < parts.length; i++) {
        const gapBp = parts[i].s[0] - parts[i - 1].s[1];
        if (gapBp > recLen / 2 || gapBp < -recLen / 2) continue;
        if (parts[i].a - parts[i - 1].b < 1) continue;
        ctx.moveTo(parts[i - 1].b, cy);
        ctx.lineTo(parts[i].a, cy);
      }
      ctx.stroke();
    }
    const leftmost = parts[0];
    const rightmost = parts[parts.length - 1];
    const arrowRight = f.strand > 0 && !f.partial3;
    const arrowLeft = f.strand < 0 && !f.partial3;
    for (const q of parts) {
      const a = Math.max(q.a, -10), b = Math.min(Math.max(q.b, a + 1.5), width + 10);
      const w = b - a;
      const head = Math.min(glyphH * 0.55, w * 0.5);
      ctx.beginPath();
      if (arrowRight && q === rightmost && q.b <= width + 10 && w > 2) {
        ctx.moveTo(a, y0);
        ctx.lineTo(b - head, y0);
        ctx.lineTo(b, cy);
        ctx.lineTo(b - head, y0 + glyphH);
        ctx.lineTo(a, y0 + glyphH);
        ctx.closePath();
      } else if (arrowLeft && q === leftmost && q.a >= -10 && w > 2) {
        ctx.moveTo(b, y0);
        ctx.lineTo(a + head, y0);
        ctx.lineTo(a, cy);
        ctx.lineTo(a + head, y0 + glyphH);
        ctx.lineTo(b, y0 + glyphH);
        ctx.closePath();
      } else {
        ctx.rect(a, y0, w, glyphH);
      }
      if (f.pseudo) {
        ctx.fillStyle = P.bg;
        ctx.fill();
        ctx.fillStyle = stripes(ctx, style.fill);
        ctx.fill();
        ctx.strokeStyle = style.fill;
        ctx.stroke();
      } else {
        ctx.fillStyle = style.fill;
        ctx.globalAlpha = selected ? 1 : P.dark ? 0.86 : 0.92;
        ctx.fill();
        ctx.globalAlpha = 1;
      }
    }
    const x0 = Math.max(leftmost.a, 0);
    const x1 = Math.min(rightmost.b, width);
    hits.push({ x0, x1: Math.max(x1, x0 + 2), y0, y1: y0 + glyphH, f });
    if (hitMap && hitMap[f.id]) {
      // has a hit in the last database search: a teal line under the gene
      ctx.fillStyle = P.dark ? '#5fd0cc' : '#0e7c7b';
      ctx.fillRect(x0, y0 + glyphH + 1, Math.max(x1, x0 + 2) - x0, 2.5);
    }
    if (picks.ids.length && picks.ids.includes(f.id)) {
      // ticked in the gene list (or Ctrl/⌘-clicked): an amber frame, easy to spot among the neighbours
      ctx.save();
      const w = Math.max(x1, x0 + 2) - x0;
      ctx.fillStyle = P.dark ? 'rgba(255, 201, 74, 0.22)' : 'rgba(242, 169, 0, 0.2)';
      ctx.fillRect(x0 - 3, y0 - 3, w + 6, glyphH + 6);
      ctx.strokeStyle = P.dark ? '#ffc94a' : '#d99400';
      ctx.lineWidth = 2.5;
      ctx.strokeRect(x0 - 3, y0 - 3, w + 6, glyphH + 6);
      ctx.restore();
    }
    // label: inside when it fits, otherwise after the glyph if packing left room
    ctx.font = LABEL_FONT;
    const label = labelOf(f);
    const tw = ctx.measureText(label).width;
    const w = x1 - x0;
    if (tw + 14 <= w) {
      ctx.fillStyle = f.pseudo ? P.ink : '#ffffff';
      ctx.textAlign = 'center';
      ctx.fillText(label, (x0 + x1) / 2 + (f.strand > 0 ? -2 : f.strand < 0 ? 2 : 0), cy + 0.5);
      ctx.textAlign = 'left';
    } else if (p.outside && 5 + tw <= p.room - 2 && x1 + 5 + tw < width + 2) {
      ctx.fillStyle = selected ? P.ink : P.muted;
      ctx.fillText(label, x1 + 5, cy + 0.5);
      hits[hits.length - 1].x1 = x1 + 5 + tw; // label is clickable too
    }
  }

  // ------- interaction -------
  type DragMode = 'none' | 'pan' | 'zoom' | 'select' | 'lens';
  let dragMode: DragMode = 'none';
  let dragX0 = 0;
  let dragX1 = 0;
  let dragStart0 = 0;
  let dragEnd0 = 0;
  let moved = false;

  function hitAt(x: number, y: number): FeatureLite | null {
    for (let i = hits.length - 1; i >= 0; i--) {
      const h = hits[i];
      if (x >= h.x0 - 2 && x <= h.x1 + 2 && y >= h.y0 - 3 && y <= h.y1 + 3) return h.f;
    }
    return null;
  }

  function local(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    return { x: unzoom(e.clientX - r.left), y: unzoom(e.clientY - r.top) };
  }

  // the window of the sequence pane can be dragged by the grip under the ruler
  const LENS_GRIP_H = 11, LENS_GRIP_MIN = 26;
  let lensHover = $state(false);
  let lensDrag0 = 0;
  function onLensGrip(x: number, y: number): boolean {
    if (!app.settings.showSeqPane || app.lensSpan <= 0 || y < RULER_H || y > RULER_H + LENS_GRIP_H + 2) return false;
    const a = X(app.lensCenter - app.lensSpan / 2), b = X(app.lensCenter + app.lensSpan / 2);
    if (b - a >= width * 0.92) return false;
    const mid = (a + b) / 2, half = Math.max(b - a, LENS_GRIP_MIN) / 2 + 2;
    return x >= mid - half && x <= mid + half;
  }

  function onDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const { x, y } = local(e);
    if (!e.shiftKey && onLensGrip(x, y)) {
      dragX0 = dragX1 = x;
      lensDrag0 = app.lensCenter;
      moved = true;
      dragMode = 'lens';
      cursor = 'ew-resize';
      window.addEventListener('mousemove', onDragMove);
      window.addEventListener('mouseup', onUp, { once: true });
      return;
    }
    dragX0 = dragX1 = x;
    dragStart0 = app.start;
    dragEnd0 = app.end;
    moved = false;
    dragMode = e.shiftKey ? 'select' : y < RULER_H ? 'zoom' : 'pan';
    if (dragMode === 'pan') cursor = 'grabbing';
    window.addEventListener('mousemove', onDragMove);
    window.addEventListener('mouseup', onUp, { once: true });
  }

  function onDragMove(e: MouseEvent) {
    const { x } = local(e);
    dragX1 = x;
    if (Math.abs(dragX1 - dragX0) > 3) moved = true;
    if (!moved) return;
    tooltip = null;
    if (dragMode === 'lens') {
      moveLens(lensDrag0 + ((dragX1 - dragX0) / width) * (app.end - app.start));
    } else if (dragMode === 'pan') {
      const dbp = ((dragX1 - dragX0) / width) * (dragEnd0 - dragStart0);
      setView(dragStart0 - dbp, dragEnd0 - dbp);
    } else {
      schedule();
    }
  }

  function onUp(e: MouseEvent) {
    window.removeEventListener('mousemove', onDragMove);
    const mode = dragMode;
    dragMode = 'none';
    cursor = 'grab';
    if (mode === 'lens') {
      schedule();
      return;
    }
    const { x, y } = local(e);
    if (!moved) {
      if (mode === 'zoom') {
        const c = posAt(x);
        const span = app.end - app.start;
        setView(c - span / 2, c + span / 2);
      } else {
        if (covHead && y >= covHead.y && y < covHead.y + COV_HEAD_H - 6) {
          rna.covCollapsed = !rna.covCollapsed;
          schedule();
          return;
        }
        const f = hitAt(x, y);
        if (addKey(e) && !f) return; // Ctrl/⌘-click beside the genes keeps the selection
        if (f && addKey(e)) {
          // Ctrl/⌘-click adds the gene to (or removes it from) the multiple selection
          if (!picks.ids.length && app.selected !== null) setPicks([app.selected]);
          togglePick(f.id);
          schedule();
          return;
        }
        // a plain click only shows the gene: the ticked selection is kept
        if (f || app.selected !== null) selectFeature(f ? f.id : null);
        else app.region = null;
        // move the sequence pane: to the start codon of a clicked gene, or to the clicked base
        if (f) lensToFeature(f);
        else { app.lensCenter = Math.floor(posAt(x)); app.lensAnchor = null; }
      }
    } else if (mode === 'zoom' || mode === 'select') {
      const a = posAt(Math.max(0, Math.min(dragX0, dragX1)));
      const b = posAt(Math.min(width, Math.max(dragX0, dragX1)));
      if (b - a >= 1) {
        if (mode === 'zoom') setView(a, b);
        else selectRegion(Math.round(a), Math.round(b));
      }
    }
    recordPlace();
    schedule();
  }

  function onContext(e: MouseEvent) {
    const { x, y } = local(e);
    const f = hitAt(x, y);
    if (!f) return;
    tooltip = null;
    openFeatureMenu(e, f.id, 'view');
  }

  function onMove(e: MouseEvent) {
    if (dragMode !== 'none') return;
    const { x, y } = local(e);
    app.hoverPos = posAt(x);
    const f = hitAt(x, y);
    const onHead = !f && covHead !== null && y >= covHead.y && y < covHead.y + COV_HEAD_H - 6;
    const grip = onLensGrip(x, y);
    if (grip !== lensHover) { lensHover = grip; schedule(); }
    cursor = grip ? 'ew-resize' : f || onHead ? 'pointer' : y < RULER_H ? 'zoom-in' : e.shiftKey ? 'text' : 'grab';
    if (grip) { tooltip = null; covTip = { x, y: y + 8, lines: ['Drag to move the window of the sequence pane', 'Double-click a gene to go to its first codon'] }; return; }
    tooltip = f ? { x, y, f } : null;
    covTip = null;
    const ur = userRows.find((r) => y >= r.y && y < r.y + r.h);
    if (!f && ur) {
      const lines = userTip(ur, x);
      if (lines.length) covTip = { x, y, lines };
    } else if (!f && covTracks.length && y >= covTracks[0].y) {
      const pos = posAt(x);
      const lines: string[] = [];
      for (const t of covTracks) {
        const c = cov.cov.get(t.s.id);
        if (!c) continue;
        const i = Math.floor(((pos - c.start) / (c.end - c.start)) * c.forward.length);
        if (i < 0 || i >= c.forward.length) continue;
        const v = trackValue(t, i);
        if (!v) continue;
        const nm = t.members.length > 1 ? `${t.s.condition} (mean)` : t.s.name;
        lines.push(libraryOf(t.s) === 'unstranded' ? `${nm}: ${fmtDepth(v[0])}` : `${nm}: + ${fmtDepth(v[0])}   − ${fmtDepth(v[1])}`);
      }
      if (lines.length) covTip = { x, y, lines: [`Position ${num(Math.floor(pos) + 1)}${rna.normalize ? ', depth per million reads' : ', depth (reads)'}`, ...lines] };
    }
    schedule();
  }

  function onLeave() {
    app.hoverPos = null;
    tooltip = null;
    covTip = null;
    schedule();
  }

  function onDbl(e: MouseEvent) {
    const { x, y } = local(e);
    // centre on the gene (or the clicked point) and keep the current zoom
    const f = hitAt(x, y);
    const span = app.end - app.start;
    const c = f ? (f.start + f.end) / 2 : posAt(x);
    setView(c - span / 2, c + span / 2);
    if (f) {
      selectFeature(f.id);
      // the sequence pane goes to the first codon of the gene
      lensToFeature(f);
    } else app.lensCenter = Math.floor(c);
    recordPlace();
  }

  function onWheel(e: WheelEvent) {
    const { x, y } = local(e);
    // over the sample tracks, a vertical wheel scrolls them when they overflow
    if (!e.ctrlKey && !e.shiftKey && Math.abs(e.deltaY) > Math.abs(e.deltaX) && covTracks.length && y >= covTracks[0].y && host.scrollHeight > host.clientHeight + 2) {
      return;
    }
    e.preventDefault();
    const horizontal = Math.abs(e.deltaX) > Math.abs(e.deltaY) || e.shiftKey;
    if (horizontal && !e.ctrlKey) {
      const d = e.shiftKey && !e.deltaX ? e.deltaY : e.deltaX;
      pan(d * bpPerPx());
    } else {
      const unit = e.deltaMode === 1 ? 30 : e.deltaMode === 2 ? 300 : 1;
      const factor = Math.exp(e.deltaY * unit * (e.ctrlKey ? 0.01 : 0.0022));
      zoom(factor, posAt(x));
    }
    recordPlace();
  }

  onMount(() => {
    const ro = new ResizeObserver(() => {
      width = Math.max(200, host.clientWidth);
      schedule();
    });
    ro.observe(host);
    canvas.addEventListener('wheel', onWheel, { passive: false });
    const mq = matchMedia('(prefers-color-scheme: dark)');
    const onScheme = () => schedule();
    mq.addEventListener('change', onScheme);
    document.fonts?.ready.then(() => schedule());
    return () => {
      ro.disconnect();
      canvas.removeEventListener('wheel', onWheel);
      mq.removeEventListener('change', onScheme);
      cancelAnimationFrame(raf);
    };
  });

  // fetch data and redraw whenever the view or settings change
  $effect(() => {
    const g = app.genome;
    const rec = currentRecord();
    const { start, end, record, version } = app;
    const s = app.settings;
    void s.theme; void s.mergeGenes; void s.hiddenKinds.length; void s.showFrames; void s.showSequence; void s.showGcSkew; void s.showGcFrame;
    void app.selected; void picks.ids; void hitMap; void app.region; void app.primerMarks; void tick; void width;
    if (!g || !rec) return;
    if (g.id !== lastGenome) {
      data.reset();
      cov.reset();
      lastGenome = g.id;
    }
    data.ensure(g.id, version, record, rec.length, start, end, rec.hasSequence, s.geneticCode, width, s.showGc || s.showGcSkew);
    const ids = rna.samples.filter((x) => x.status === 'done').map((x) => x.id);
    void app.lensCenter; void app.lensSpan; void app.settings.labelBy; void currentPredictions(); void tracks.version; void tracks.hidden.length; void app.settings.showPredictions; void rna.groupTracks; void rna.covCollapsed; void rna.novel; void rna.showNovel; void rna.hiddenSamples.length; void rna.normalize; void rna.library; void rna.scale; void rna.samples.map((x) => x.condition + x.name).join();
    cov.ensure(ids, rna.version, record, start, end, width, rna.expanded);
    schedule();
  });
</script>

<div class="track" bind:this={host} style:cursor onscroll={() => { updateBelow(); schedule(); }}>
  <canvas
    bind:this={canvas}
    onmousedown={onDown}
    onmousemove={onMove}
    onmouseleave={onLeave}
    ondblclick={onDbl}
    oncontextmenu={onContext}
    aria-label="Locus view: drag to move, wheel to zoom, Shift+drag to select a region, click a feature for details, Ctrl/⌘-click to select several, right-click for FASTA"
  ></canvas>
  {#if below.count}
    <div class="more-below">
      <button onclick={() => host?.scrollTo({ top: below.y - 40, behavior: 'smooth' })} title="Some tracks are below the visible part of the view: click, or scroll inside the view">
        ▼ {below.count} {below.count === 1 ? 'track' : 'tracks'} below ({below.what})
      </button>
      {#if !rna.groupTracks && below.what.includes('RNA-seq') && new Set(rna.samples.map((x) => x.condition)).size < rna.samples.length}
        <button onclick={() => (rna.groupTracks = true)} title="Draw one track per condition (the mean of its replicates) instead of one per sample; switch back in the Tracks menu">One track per condition</button>
      {/if}
    </div>
  {/if}
  {#if covTip}
    <div class="tip" style:left="{Math.min(covTip.x + 14, width - 290)}px" style:top="{covTip.y + 16}px">
      {#each covTip.lines as l, i (i)}<div class:tip-loc={i === 0}>{l}</div>{/each}
    </div>
  {/if}
  {#if tooltip}
    {@const f = tooltip.f}
    <div class="tip" style:left="{Math.min(tooltip.x + 14, width - 290)}px" style:top="{tooltip.y + 16}px">
      <div class="tip-head">
        <span class="swatch" style:background={kindStyle(f.kind).fill}></span>
        <strong>{f.name}</strong>
        <span class="kind">{f.kind}{f.pseudo ? ', pseudo' : ''}</span>
      </div>
      {#if f.locusTag && f.locusTag !== f.name}<div class="tip-loc">{f.locusTag}</div>{/if}
      {#if f.product}<div>{f.product}</div>{/if}
      <div class="tip-loc">
        {num(f.start + 1)}–{num(f.end)} ({strandSymbol(f.strand)}), {bp(f.end - f.start)}
      </div>
    </div>
  {/if}
</div>

<style>
  .track {
    position: relative;
    width: 100%;
    height: 100%;
    overflow-y: auto;
    overflow-x: hidden;
    background: var(--track-bg);
    user-select: none;
  }
  canvas {
    display: block;
  }
  .track {
    scrollbar-gutter: stable;
  }
  .track::-webkit-scrollbar {
    width: 10px;
  }
  .track::-webkit-scrollbar-thumb {
    background: color-mix(in oklab, var(--ink-muted) 45%, transparent);
    border-radius: 5px;
  }
  .more-below {
    position: sticky;
    bottom: 8px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    gap: 6px;
    width: max-content;
    margin-top: -40px;
    z-index: 4;
  }
  .more-below button {
    height: 30px;
    padding: 0 14px;
    border-radius: 15px;
    background: var(--accent);
    color: #fff;
    border: none;
    font-size: 12.5px;
    font-weight: 600;
    box-shadow: 0 4px 14px rgb(0 0 0 / 0.25);
  }
  .more-below button + button {
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
  }
  .tip {
    position: absolute;
    pointer-events: none;
    z-index: 5;
    max-width: 290px;
    padding: 7px 10px;
    border-radius: 6px;
    background: var(--tip-bg);
    color: var(--tip-ink);
    font-size: 12.5px;
    line-height: 1.35;
    box-shadow: 0 6px 20px rgb(10 20 30 / 0.18);
  }
  .tip-head {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .tip-head strong {
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind {
    opacity: 0.7;
    margin-left: auto;
    white-space: nowrap;
  }
  .swatch {
    width: 9px;
    height: 9px;
    border-radius: 2px;
    flex: none;
  }
  .tip-loc {
    opacity: 0.8;
    font-variant-numeric: tabular-nums;
  }
</style>
