<script lang="ts">
  import { onMount } from 'svelte';
  import { app, currentRecord, focusFeature, isDark, pan, recordPlace, selectFeature, setView, zoom } from '../lib/store.svelte';
  import { ViewData, SEQ_MAX_SPAN } from '../lib/viewdata';
  import { kindStyle, BASE_COLORS } from '../lib/colors';
  import { aaAt, codeById, complement, forwardFrame, reverseFrame } from '../lib/seq';
  import { bp, num, strandSymbol, tickLabel } from '../lib/format';
  import type { FeatureLite } from '../lib/types';

  // ---- layout (CSS pixels) ----
  const RULER_H = 30;
  const GC_H = 46;
  const LANE_H = 21;
  const GLYPH_H = 13;
  const FRAME_H = 15;
  const SEQ_H = 34;
  const MAX_LANES = 14;
  const PAD_X = 0;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(800);
  let height = $state(300);
  let tick = $state(0); // bumped when data arrives
  let tooltip = $state<{ x: number; y: number; f: FeatureLite } | null>(null);
  let cursor = $state('grab');

  const data = new ViewData(() => tick++);

  interface Hit {
    x0: number;
    x1: number;
    y0: number;
    y1: number;
    f: FeatureLite;
  }
  let hits: Hit[] = [];
  let lastGenome = -1;

  // geometry of the last drawn frame, used by mouse handlers
  let geo = { rulerY: 0, gcY: 0, fwdY: 0, fwdLanes: 0, framesFwdY: 0, seqY: 0, framesRevY: 0, revY: 0, revLanes: 0 };

  function bpPerPx() {
    return (app.end - app.start) / Math.max(1, width);
  }
  function X(pos: number) {
    return PAD_X + ((pos - app.start) / (app.end - app.start)) * (width - 2 * PAD_X);
  }
  function posAt(x: number) {
    return app.start + ((x - PAD_X) / (width - 2 * PAD_X)) * (app.end - app.start);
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
      dark: isDark(),
    };
  }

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
  }

  const CODING = new Set(['CDS', 'gene', 'mRNA', 'exon']);

  function pack(list: FeatureLite[]): { placed: Placed[]; lanes: number } {
    // Far out, packing thousands of 1-px features is noise: use one lane for
    // coding features and one for everything else.
    if (bpPerPx() > 250) {
      const placed = list.map((f) => ({ f, lane: CODING.has(f.kind) ? 0 : 1 }));
      placed.sort((p, q) => p.lane - q.lane);
      return { placed, lanes: placed.some((p) => p.lane === 1) ? 2 : 1 };
    }
    const sorted = [...list].sort((p, q) => p.start - q.start || q.end - p.end);
    const ends: number[] = [];
    const placed: Placed[] = [];
    for (const f of sorted) {
      const x0 = f.wraps ? -1e9 : X(f.start);
      const x1 = f.wraps ? 1e9 : X(f.end);
      let lane = ends.findIndex((e) => e + 3 <= x0);
      if (lane < 0) {
        if (ends.length < MAX_LANES) {
          lane = ends.length;
          ends.push(x1);
        } else {
          lane = ends.indexOf(Math.min(...ends));
          ends[lane] = Math.max(ends[lane], x1);
        }
      } else {
        ends[lane] = x1;
      }
      placed.push({ f, lane });
    }
    return { placed, lanes: Math.max(1, ends.length) };
  }

  // ------- drawing -------
  let raf = 0;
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
    const showFrames = app.settings.showFrames && hasSeq && span <= SEQ_MAX_SPAN;
    const framesHint = app.settings.showFrames && hasSeq && span > SEQ_MAX_SPAN;
    const seqReady = hasSeq && span <= SEQ_MAX_SPAN && data.hasSequenceFor(app.record, app.start, app.end);

    // features & lanes
    const vis = visibleFeatures();
    const fwd = pack(vis.filter((f) => f.strand >= 0));
    const rev = pack(vis.filter((f) => f.strand < 0));

    // vertical layout
    let y = 0;
    const rulerY = y; y += RULER_H;
    const gcY = y; if (showGc) y += GC_H;
    y += 6;
    const fwdY = y; y += fwd.lanes * LANE_H;
    const framesFwdY = y; if (showFrames) y += 3 * FRAME_H;
    const seqY = y; y += SEQ_H;
    const framesRevY = y; if (showFrames) y += 3 * FRAME_H;
    const revY = y; y += rev.lanes * LANE_H;
    y += 10;
    geo = { rulerY, gcY, fwdY, fwdLanes: fwd.lanes, framesFwdY, seqY, framesRevY, revY, revLanes: rev.lanes };
    const H = Math.max(y, host.clientHeight);
    if (H !== height) height = H;

    const dpr = window.devicePixelRatio || 1;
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
    const sans = '"Atkinson Hyperlegible Next", system-ui, sans-serif';
    const mono = '"Atkinson Hyperlegible Mono", ui-monospace, monospace';

    // ---- ruler ----
    drawRuler(ctx, P, rulerY, sans, span);

    // ---- GC ----
    if (showGc) drawGc(ctx, P, gcY, sans);

    // ---- frames ----
    if (showFrames) {
      drawFrames(ctx, P, framesFwdY, false, seqReady, ppb, mono, sans, rec.length);
      drawFrames(ctx, P, framesRevY, true, seqReady, ppb, mono, sans, rec.length);
    }

    // ---- sequence / axis ----
    drawSequence(ctx, P, seqY, seqReady, ppb, mono, hasSeq);
    if (framesHint) {
      const msg = `Codoni di stop nei 6 frame sotto i ${bp(SEQ_MAX_SPAN)}: avvicina lo zoom`;
      ctx.font = `11.5px ${sans}`;
      const tw = ctx.measureText(msg).width;
      const mid = seqY + SEQ_H / 2;
      ctx.fillStyle = P.bg;
      ctx.fillRect(width / 2 - tw / 2 - 10, mid - 9, tw + 20, 18);
      ctx.fillStyle = P.faint;
      ctx.textAlign = 'center';
      ctx.fillText(msg, width / 2, mid + 0.5);
      ctx.textAlign = 'left';
    }

    // ---- features ----
    hits = [];
    ctx.font = `600 11px ${sans}`;
    for (const { f, lane } of fwd.placed) {
      const cy = fwdY + (fwd.lanes - 1 - lane) * LANE_H + LANE_H / 2;
      drawFeature(ctx, P, f, cy, rec.length);
    }
    for (const { f, lane } of rev.placed) {
      const cy = revY + lane * LANE_H + LANE_H / 2;
      drawFeature(ctx, P, f, cy, rec.length);
    }
    // selected on top
    const sel = hits.find((h) => h.f.id === app.selected);
    if (sel) {
      ctx.strokeStyle = P.accent;
      ctx.lineWidth = 2;
      roundRect(ctx, sel.x0 - 2, sel.y0 - 2, sel.x1 - sel.x0 + 4, sel.y1 - sel.y0 + 4, 4);
      ctx.stroke();
    }

    // strand labels
    ctx.font = `11px ${sans}`;
    ctx.fillStyle = P.faint;
    ctx.textAlign = 'right';
    ctx.fillText('+', width - 6, fwdY + 8);
    ctx.fillText('−', width - 6, revY + rev.lanes * LANE_H - 8);
    ctx.textAlign = 'left';

    // hover line
    if (app.hoverPos !== null && dragMode === 'none') {
      const hx = X(Math.floor(app.hoverPos) + (ppb > 4 ? 0.5 : 0));
      ctx.strokeStyle = P.faint;
      ctx.lineWidth = 1;
      ctx.setLineDash([2, 3]);
      ctx.beginPath();
      ctx.moveTo(Math.round(hx) + 0.5, rulerY + RULER_H);
      ctx.lineTo(Math.round(hx) + 0.5, H);
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // region selection on the ruler
    if (dragMode === 'region') {
      const a = Math.min(dragX0, dragX1), b = Math.max(dragX0, dragX1);
      ctx.fillStyle = P.accent;
      ctx.globalAlpha = 0.14;
      ctx.fillRect(a, 0, b - a, H);
      ctx.globalAlpha = 1;
      ctx.strokeStyle = P.accent;
      ctx.lineWidth = 1;
      ctx.strokeRect(a + 0.5, 0.5, b - a - 1, H - 1);
    }
  }

  function niceStep(raw: number): number {
    const p = Math.pow(10, Math.floor(Math.log10(Math.max(raw, 1))));
    for (const m of [1, 2, 5, 10]) if (m * p >= raw) return m * p;
    return 10 * p;
  }

  function drawRuler(ctx: CanvasRenderingContext2D, P: ReturnType<typeof palette>, y: number, sans: string, span: number) {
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

  function drawGc(ctx: CanvasRenderingContext2D, P: ReturnType<typeof palette>, y: number, sans: string) {
    const gc = data.gc;
    const top = y + 6, h = GC_H - 14;
    ctx.fillStyle = P.faint;
    ctx.font = `11px ${sans}`;
    if (!gc || gc.record !== app.record) return;
    const vals = gc.gc.filter((v) => v >= 0);
    if (!vals.length) return;
    let lo = Math.min(...vals, gc.mean), hi = Math.max(...vals, gc.mean);
    const padv = Math.max(0.02, (hi - lo) * 0.1);
    lo = Math.max(0, lo - padv);
    hi = Math.min(1, hi + padv);
    const Y = (v: number) => top + h - ((v - lo) / (hi - lo)) * h;
    const n = gc.gc.length;
    const bx = (i: number) => X(gc.start + ((gc.end - gc.start) * (i + 0.5)) / n);
    // mean line
    ctx.strokeStyle = P.faint;
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(0, Math.round(Y(gc.mean)) + 0.5);
    ctx.lineTo(width, Math.round(Y(gc.mean)) + 0.5);
    ctx.stroke();
    ctx.setLineDash([]);
    // area
    ctx.beginPath();
    let started = false;
    for (let i = 0; i < n; i++) {
      const v = gc.gc[i];
      if (v < 0) continue;
      const x = bx(i);
      if (!started) {
        ctx.moveTo(x, Y(v));
        started = true;
      } else ctx.lineTo(x, Y(v));
    }
    ctx.strokeStyle = P.gc;
    ctx.lineWidth = 1.25;
    ctx.stroke();
    ctx.lineWidth = 1;
    ctx.fillStyle = P.muted;
    ctx.fillText(`GC ${(gc.mean * 100).toLocaleString('it-IT', { maximumFractionDigits: 1 })}% medio`, 8, y + GC_H - 5);
  }

  function drawFrames(ctx: CanvasRenderingContext2D, P: ReturnType<typeof palette>, y: number, reverse: boolean, ready: boolean, ppb: number, mono: string, sans: string, recLen: number) {
    for (let i = 0; i < 3; i++) {
      ctx.fillStyle = i % 2 === 0 ? P.band : P.bg;
      ctx.fillRect(0, y + i * FRAME_H, width, FRAME_H);
    }
    if (!ready || !data.marks) return;
    const code = codeById(app.settings.geneticCode);
    const codonPx = ppb * 3;
    const lettersMode = codonPx >= 10;
    for (let i = 0; i < 3; i++) {
      const frame = reverse ? 3 + i : i;
      const rowY = y + i * FRAME_H;
      if (lettersMode) {
        ctx.font = `${Math.min(12, codonPx * 0.8)}px ${mono}`;
        ctx.textAlign = 'center';
        const first = Math.floor(app.start) - 3;
        for (let pos = first; pos < app.end + 3; pos++) {
          const f = reverse ? reverseFrame(pos, recLen) : forwardFrame(pos);
          if (f !== frame) continue;
          const aa = aaAt(data.seq, data.seqStart, pos, reverse, code);
          if (!aa) continue;
          const x0 = X(pos), x1 = X(pos + 3);
          if (aa === '*') {
            ctx.fillStyle = P.stop;
            ctx.fillRect(x0, rowY + 1, x1 - x0, FRAME_H - 2);
            ctx.fillStyle = '#fff';
          } else if (aa === 'M') {
            ctx.fillStyle = P.start;
            ctx.globalAlpha = 0.22;
            ctx.fillRect(x0, rowY + 1, x1 - x0, FRAME_H - 2);
            ctx.globalAlpha = 1;
            ctx.fillStyle = P.ink;
          } else {
            ctx.fillStyle = P.muted;
          }
          ctx.fillText(aa, (x0 + x1) / 2, rowY + FRAME_H / 2 + 1);
        }
        ctx.textAlign = 'left';
      } else {
        const stops = data.marks.stops[frame];
        // thin dark ticks like Artemis; open reading frames read as gaps
        ctx.fillStyle = codonPx >= 2 ? P.stop : P.ink;
        ctx.globalAlpha = codonPx >= 2 ? 1 : Math.min(0.75, Math.max(0.28, codonPx * 0.9));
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
            ctx.fillRect(Math.floor(X(pos)), rowY + FRAME_H - 5, Math.max(1, codonPx), 4);
          }
        }
      }
      ctx.fillStyle = i % 2 === 0 ? P.band : P.bg;
      ctx.fillRect(0, rowY, 20, FRAME_H);
      ctx.fillStyle = P.muted;
      ctx.font = `10px ${sans}`;
      ctx.fillText(reverse ? `−${i + 1}` : `+${i + 1}`, 4, rowY + FRAME_H / 2 + 1);
    }
  }

  function drawSequence(ctx: CanvasRenderingContext2D, P: ReturnType<typeof palette>, y: number, ready: boolean, ppb: number, mono: string, hasSeq: boolean) {
    const mid = y + SEQ_H / 2;
    if (ready && ppb >= 1.2 && app.settings.showSequence) {
      const first = Math.max(Math.floor(app.start), data.seqStart);
      const last = Math.min(Math.ceil(app.end), data.seqStart + data.seq.length);
      const letters = ppb >= 8;
      ctx.font = `${Math.min(13, ppb * 0.85)}px ${mono}`;
      ctx.textAlign = 'center';
      for (let pos = first; pos < last; pos++) {
        const b = data.seq[pos - data.seqStart];
        const c = complement(b);
        const x0 = X(pos), x1 = X(pos + 1);
        if (letters) {
          ctx.fillStyle = BASE_COLORS[b] ?? P.muted;
          ctx.fillText(b, (x0 + x1) / 2, mid - 8);
          ctx.fillStyle = BASE_COLORS[c] ?? P.muted;
          ctx.globalAlpha = 0.75;
          ctx.fillText(c, (x0 + x1) / 2, mid + 8);
          ctx.globalAlpha = 1;
        } else {
          ctx.fillStyle = BASE_COLORS[b] ?? P.muted;
          ctx.fillRect(x0, mid - 13, Math.max(1, x1 - x0), 10);
          ctx.fillStyle = BASE_COLORS[c] ?? P.muted;
          ctx.globalAlpha = 0.6;
          ctx.fillRect(x0, mid + 3, Math.max(1, x1 - x0), 10);
          ctx.globalAlpha = 1;
        }
      }
      ctx.textAlign = 'left';
      return;
    }
    // double-strand spine
    ctx.strokeStyle = hasSeq ? P.muted : P.line;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, Math.round(mid - 3) + 0.5);
    ctx.lineTo(width, Math.round(mid - 3) + 0.5);
    ctx.moveTo(0, Math.round(mid + 3) + 0.5);
    ctx.lineTo(width, Math.round(mid + 3) + 0.5);
    ctx.stroke();
  }

  function roundRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number) {
    ctx.beginPath();
    ctx.roundRect(x, y, Math.max(w, 1), h, Math.min(r, w / 2, h / 2));
  }

  function drawFeature(ctx: CanvasRenderingContext2D, P: ReturnType<typeof palette>, f: FeatureLite, cy: number, recLen: number) {
    const style = kindStyle(f.kind);
    const spans: [number, number, number][] = f.spans ?? [[f.start, f.end, f.strand]];
    const y0 = cy - GLYPH_H / 2;
    const selected = f.id === app.selected;
    // order spans left to right for drawing
    const parts = spans
      .map((s) => ({ a: X(s[0]), b: X(s[1]), s }))
      .filter((p) => p.b >= -50 && p.a <= width + 50)
      .sort((p, q) => p.a - q.a);
    if (!parts.length) return;
    // connectors (introns) between neighbouring spans
    if (parts.length > 1) {
      ctx.strokeStyle = style.fill;
      ctx.lineWidth = 1;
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
    for (const p of parts) {
      const a = Math.max(p.a, -10), b = Math.min(Math.max(p.b, a + 1), width + 10);
      const w = b - a;
      const head = Math.min(7, w * 0.45);
      ctx.beginPath();
      if (arrowRight && p === rightmost && p.b <= width + 10 && w > 2) {
        ctx.moveTo(a, y0);
        ctx.lineTo(b - head, y0);
        ctx.lineTo(b, cy);
        ctx.lineTo(b - head, y0 + GLYPH_H);
        ctx.lineTo(a, y0 + GLYPH_H);
        ctx.closePath();
      } else if (arrowLeft && p === leftmost && p.a >= -10 && w > 2) {
        ctx.moveTo(b, y0);
        ctx.lineTo(a + head, y0);
        ctx.lineTo(a, cy);
        ctx.lineTo(a + head, y0 + GLYPH_H);
        ctx.lineTo(b, y0 + GLYPH_H);
        ctx.closePath();
      } else {
        ctx.rect(a, y0, w, GLYPH_H);
      }
      if (f.pseudo) {
        ctx.fillStyle = P.bg;
        ctx.fill();
        ctx.fillStyle = stripes(ctx, style.fill);
        ctx.fill();
        ctx.strokeStyle = style.fill;
        ctx.lineWidth = 1;
        ctx.stroke();
      } else {
        ctx.fillStyle = style.fill;
        ctx.globalAlpha = selected ? 1 : P.dark ? 0.85 : 0.9;
        ctx.fill();
        ctx.globalAlpha = 1;
      }
    }
    const x0 = Math.max(leftmost.a, 0);
    const x1 = Math.min(rightmost.b, width);
    hits.push({ x0, x1: Math.max(x1, x0 + 2), y0, y1: y0 + GLYPH_H, f });
    // label inside the body when it fits
    const w = x1 - x0;
    if (w > 28) {
      const label = f.name;
      const tw = ctx.measureText(label).width;
      if (tw + 14 <= w) {
        ctx.fillStyle = f.pseudo ? P.ink : '#ffffff';
        ctx.textAlign = 'center';
        ctx.fillText(label, (x0 + x1) / 2 + (f.strand > 0 ? -2 : f.strand < 0 ? 2 : 0), cy + 0.5);
        ctx.textAlign = 'left';
      }
    }
  }

  // ------- interaction -------
  type DragMode = 'none' | 'pan' | 'region';
  let dragMode: DragMode = 'none';
  let dragX0 = 0;
  let dragX1 = 0;
  let dragStart0 = 0;
  let dragEnd0 = 0;
  let moved = false;
  let downOnRuler = false;

  function hitAt(x: number, y: number): FeatureLite | null {
    for (let i = hits.length - 1; i >= 0; i--) {
      const h = hits[i];
      if (x >= h.x0 - 2 && x <= h.x1 + 2 && y >= h.y0 - 3 && y <= h.y1 + 3) return h.f;
    }
    return null;
  }

  function local(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function onDown(e: MouseEvent) {
    if (e.button !== 0) return;
    const { x, y } = local(e);
    dragX0 = dragX1 = x;
    dragStart0 = app.start;
    dragEnd0 = app.end;
    moved = false;
    downOnRuler = y < RULER_H || e.shiftKey;
    dragMode = downOnRuler ? 'region' : 'pan';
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
    if (dragMode === 'pan') {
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
    const { x, y } = local(e);
    if (!moved) {
      if (mode === 'region' && y < RULER_H) {
        // click on the ruler: centre there
        const c = posAt(x);
        const span = app.end - app.start;
        setView(c - span / 2, c + span / 2);
      } else {
        const f = hitAt(x, y);
        selectFeature(f ? f.id : null);
      }
    } else if (mode === 'region') {
      const a = posAt(Math.min(dragX0, dragX1));
      const b = posAt(Math.max(dragX0, dragX1));
      if (b - a >= 1) setView(a, b);
    }
    recordPlace();
    schedule();
  }

  function onMove(e: MouseEvent) {
    if (dragMode !== 'none') return;
    const { x, y } = local(e);
    app.hoverPos = posAt(x);
    const f = hitAt(x, y);
    cursor = f ? 'pointer' : y < RULER_H ? 'col-resize' : 'grab';
    tooltip = f ? { x, y, f } : null;
    schedule();
  }

  function onLeave() {
    app.hoverPos = null;
    tooltip = null;
    schedule();
  }

  function onDbl(e: MouseEvent) {
    const { x, y } = local(e);
    const f = hitAt(x, y);
    if (f) focusFeature(f);
    else zoom(0.5, posAt(x));
    recordPlace();
  }

  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const { x } = local(e);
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
    void s.theme; void s.mergeGenes; void s.hiddenKinds.length; void s.showFrames; void s.showSequence;
    void app.selected; void tick; void width;
    if (!g || !rec) return;
    if (g.id !== lastGenome) {
      data.reset();
      lastGenome = g.id;
    }
    data.ensure(g.id, version, record, rec.length, start, end, rec.hasSequence, s.geneticCode, width, s.showGc);
    schedule();
  });
</script>

<div class="track" bind:this={host} style:cursor>
  <canvas
    bind:this={canvas}
    onmousedown={onDown}
    onmousemove={onMove}
    onmouseleave={onLeave}
    ondblclick={onDbl}
    aria-label="Vista del locus: trascina per spostarti, rotella per lo zoom, clic su una feature per i dettagli"
  ></canvas>
  {#if tooltip}
    {@const f = tooltip.f}
    <div class="tip" style:left="{Math.min(tooltip.x + 14, width - 280)}px" style:top="{tooltip.y + 16}px">
      <div class="tip-head">
        <span class="swatch" style:background={kindStyle(f.kind).fill}></span>
        <strong>{f.name}</strong>
        <span class="kind">{f.kind}{f.pseudo ? ' · pseudo' : ''}</span>
      </div>
      <div class="tip-loc">
        {num(f.start + 1)}–{num(f.end)} ({strandSymbol(f.strand)}) · {bp(f.end - f.start)}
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
  .tip {
    position: absolute;
    pointer-events: none;
    z-index: 5;
    max-width: 280px;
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
