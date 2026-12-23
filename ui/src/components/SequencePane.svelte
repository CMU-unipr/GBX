<script lang="ts">
  import { unzoom } from '../lib/ui-scale.svelte';
  // Base-level pane (like the lower panel of Artemis): six-frame translation,
  // both DNA strands and the features, for a short window around app.lensCenter.
  import { onMount, untrack } from 'svelte';
  import { call } from '../lib/api';
  import { app, currentRecord, saveSettings, selectFeature, setView, moveLens, lensToFeature, recordPlace } from '../lib/store.svelte';
  import { aaAt, cdsFrames, codeById, complement, forwardFrame, reverseFrame } from '../lib/seq';
  import { kindStyle } from '../lib/colors';
  import { num, strandSymbol } from '../lib/format';
  import type { FeatureLite } from '../lib/types';
  import HelpButton from './HelpButton.svelte';

  /** in the tables' tab (low window) instead of under the genome view */
  let { docked = false }: { docked?: boolean } = $props();

  const CELL = 11; // px per base
  const ROW = 14;
  const FEAT = 15;
  const RULER = 13;
  const LEFT = 30;
  const H = FEAT + ROW * 3 + RULER + ROW * 2 + ROW * 3 + FEAT + 4;

  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(800);
  let tick = $state(0);
  let hover = $state<{ x: number; text: string } | null>(null);

  const span = $derived(Math.max(30, Math.floor((width - LEFT - 8) / CELL)));
  $effect(() => {
    app.lensSpan = app.settings.showSeqPane ? span : 0;
    // the pane changed width (a side panel opened): stay on the first codon of the gene
    const anchor = untrack(() => app.lensAnchor);
    if (anchor && app.lensSpan) untrack(() => lensToFeature(anchor));
  });
  const rec = $derived(currentRecord());
  const left = $derived.by(() => {
    const len = rec?.length ?? 0;
    return Math.max(0, Math.min(Math.max(0, len - span), Math.round(app.lensCenter - span / 2)));
  });

  // ---- data ----
  let seq = '';
  let seqStart = 0;
  let seqKey = '';
  let feats: FeatureLite[] = [];
  let fKey = '';
  let fA = 0, fB = 0;

  $effect(() => {
    const g = app.genome;
    const r = rec;
    if (!g || !r) return;
    const a = left, b = left + span;
    const sk = `${g.id}:${r.index}`;
    if (r.hasSequence && (seqKey !== sk || a < seqStart || b > seqStart + seq.length)) {
      const s0 = Math.max(0, a - span * 2), s1 = Math.min(r.length, b + span * 2);
      const want = `${sk}`;
      call<{ start: number; seq: string }>('get_sequence', { genomeId: g.id, record: r.index, start: s0, end: s1 }).then((x) => {
        if (`${app.genome?.id}:${app.record}` !== want) return;
        seq = x.seq;
        seqStart = x.start;
        seqKey = want;
        tick++;
      });
    }
    const fk = `${g.id}:${app.version}:${r.index}`;
    if (fKey !== fk || a < fA || b > fB) {
      const s0 = Math.max(0, a - span * 3), s1 = Math.min(r.length, b + span * 3);
      call<{ features: FeatureLite[] }>('get_features', { genomeId: g.id, record: r.index, start: s0, end: s1 }).then((x) => {
        if (`${app.genome?.id}:${app.version}:${app.record}` !== fk) return;
        feats = x.features;
        fKey = fk;
        fA = s0;
        fB = s1;
        tick++;
      });
    }
  });

  function visible(): FeatureLite[] {
    const hidden = new Set(app.settings.hiddenKinds);
    const a = left, b = left + span;
    return feats.filter((f) => !hidden.has(f.kind) && !(app.settings.mergeGenes && f.kind === 'gene' && f.hasChild) && f.end > a && f.start < b);
  }
  function labelOf(f: FeatureLite) {
    const by = app.settings.labelBy;
    return (by === 'locus_tag' ? f.locusTag : by === 'gene' ? f.gene : f.product) || f.name;
  }

  // ---- drawing ----
  const X = (pos: number) => LEFT + (pos - left) * CELL;
  let hits: { x0: number; x1: number; y0: number; y1: number; f: FeatureLite }[] = [];

  function draw() {
    if (!canvas) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(H * dpr);
    canvas.style.width = `${width}px`;
    canvas.style.height = `${H}px`;
    const ctx = canvas.getContext('2d')!;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cs = getComputedStyle(host);
    const v = (n: string) => cs.getPropertyValue(n).trim();
    const P = { bg: v('--track-bg'), ink: v('--ink'), muted: v('--ink-muted'), band: v('--band'), line: v('--line'), stop: v('--stop'), start: v('--start-codon'), accent: v('--accent') };
    const mono = v('--mono') || 'monospace';
    const sans = v('--sans') || 'sans-serif';
    ctx.fillStyle = P.bg;
    ctx.fillRect(0, 0, width, H);
    hits = [];
    const r = rec;
    if (!r) return;
    const recLen = r.length;
    const code = codeById(app.settings.geneticCode);
    const fs = visible();
    const have = (pos: number) => pos >= seqStart && pos < seqStart + seq.length;

    const yF1 = 0;
    const yFwd = FEAT;
    const yRul = yFwd + ROW * 3;
    const yDna = yRul + RULER;
    const yRev = yDna + ROW * 2;
    const yF2 = yRev + ROW * 3;

    // frame rows background + CDS bands
    const bands: { a: number; b: number; frame: number; sel: boolean }[] = [];
    for (const f of fs) {
      if (f.kind !== 'CDS' || f.wraps) continue;
      const spans = (f.spans ?? [[f.start, f.end, f.strand]]) as [number, number, number][];
      for (const s of cdsFrames(spans, f.codonStart ?? 1, recLen)) bands.push({ a: s.s, b: s.e, frame: s.frame, sel: f.id === app.selected });
    }
    for (let i = 0; i < 6; i++) {
      const y = i < 3 ? yFwd + (2 - i) * ROW : yRev + (i - 3) * ROW;
      ctx.fillStyle = i % 2 === 0 ? P.band : P.bg;
      ctx.fillRect(LEFT, y, width - LEFT, ROW);
      ctx.fillStyle = P.muted;
      ctx.font = `600 10.5px ${sans}`;
      ctx.textAlign = 'right';
      ctx.fillText(i < 3 ? `+${i + 1}` : `−${i - 2}`, LEFT - 6, y + ROW / 2 + 3.5);
      for (const bd of bands) {
        if (bd.frame !== i) continue;
        const x0 = Math.max(LEFT, X(bd.a)), x1 = Math.min(width, X(bd.b));
        if (x1 <= x0) continue;
        ctx.fillStyle = kindStyle('CDS').fill;
        ctx.globalAlpha = bd.sel ? 0.3 : 0.14;
        ctx.fillRect(x0, y, x1 - x0, ROW);
        ctx.globalAlpha = 1;
      }
    }
    ctx.textAlign = 'center';

    // amino acids (clipped to the sequence area, right of the row labels)
    ctx.save();
    ctx.beginPath();
    ctx.rect(LEFT, 0, width - LEFT, H);
    ctx.clip();
    for (let pos = left - 2; pos < left + span + 2; pos++) {
      if (!have(pos) || !have(pos + 2)) continue;
      for (const reverse of [false, true]) {
        const frame = reverse ? reverseFrame(pos, recLen) : forwardFrame(pos);
        const aa = aaAt(seq, seqStart, pos, reverse, code);
        if (!aa) continue;
        const y = frame < 3 ? yFwd + (2 - frame) * ROW : yRev + (frame - 3) * ROW;
        const x0 = X(pos), x1 = X(pos + 3);
        if (x1 < LEFT || x0 > width) continue;
        const coding = bands.some((b) => b.frame === frame && pos >= b.a && pos + 3 <= b.b);
        if (aa === '*') {
          ctx.fillStyle = P.stop;
          ctx.fillRect(x0 + 0.5, y + 1, x1 - x0 - 1, ROW - 2);
          ctx.fillStyle = '#fff';
        } else if (aa === 'M') {
          ctx.fillStyle = P.start;
          ctx.globalAlpha = 0.28;
          ctx.fillRect(x0 + 0.5, y + 1, x1 - x0 - 1, ROW - 2);
          ctx.globalAlpha = 1;
          ctx.fillStyle = P.ink;
        } else ctx.fillStyle = coding ? P.ink : P.muted;
        ctx.font = `${coding || aa === '*' ? 700 : 400} 11px ${mono}`;
        ctx.fillText(aa, (x0 + x1) / 2, y + ROW / 2 + 4);
      }
    }

    ctx.restore();
    // ruler
    ctx.fillStyle = P.muted;
    ctx.font = `10px ${sans}`;
    ctx.strokeStyle = P.line;
    for (let pos = Math.ceil(left / 10) * 10; pos < left + span; pos += 10) {
      const x = X(pos - 1) + CELL / 2; // label the base number pos (1-based)
      ctx.beginPath();
      ctx.moveTo(Math.round(x) + 0.5, yRul + RULER - 4);
      ctx.lineTo(Math.round(x) + 0.5, yRul + RULER);
      ctx.stroke();
      if (pos > 0) ctx.fillText(num(pos), x, yRul + 10);
    }

    // DNA strands
        ctx.textAlign = 'right';
    ctx.font = `600 10px ${sans}`;
    ctx.fillStyle = P.muted;
    ctx.fillText('5′', LEFT - 6, yDna + ROW / 2 + 3.5);
    ctx.fillText('3′', LEFT - 6, yDna + ROW + ROW / 2 + 3.5);
    ctx.textAlign = 'center';
    ctx.font = `11.5px ${mono}`;
    for (let pos = left; pos < left + span; pos++) {
      if (!have(pos)) continue;
      const b = seq[pos - seqStart];
      const x = X(pos) + CELL / 2;
      ctx.fillStyle = P.ink;
      ctx.fillText(b, x, yDna + ROW / 2 + 4);
      ctx.fillStyle = P.muted;
      ctx.fillText(complement(b), x, yDna + ROW + ROW / 2 + 4);
    }
    if (!seq) {
      ctx.fillStyle = P.muted;
      ctx.font = `12px ${sans}`;
      ctx.fillText(r.hasSequence ? 'Loading…' : 'This record has no sequence in the file', width / 2, yDna + ROW + 4);
    }
    // hovered position
    if (app.hoverPos !== null && app.hoverPos >= left && app.hoverPos < left + span) {
      const x = X(Math.floor(app.hoverPos));
      ctx.strokeStyle = P.accent;
      ctx.strokeRect(x + 0.5, yDna + 0.5, CELL - 1, ROW * 2 - 1);
    }

    // feature bars
    ctx.font = `600 10.5px ${sans}`;
    for (const f of fs) {
      const rev = f.strand < 0;
      const y = rev ? yF2 + 2 : yF1 + 2;
      const h = FEAT - 5;
      const x0 = Math.max(LEFT, X(f.start)), x1 = Math.min(width, X(f.end));
      if (x1 <= x0) continue;
      const sel = f.id === app.selected;
      ctx.fillStyle = kindStyle(f.kind).fill;
      ctx.globalAlpha = sel ? 1 : 0.85;
      ctx.fillRect(x0, y, x1 - x0, h);
      ctx.globalAlpha = 1;
      if (sel) {
        ctx.strokeStyle = P.ink;
        ctx.lineWidth = 2;
        ctx.strokeRect(x0 + 1, y + 1, x1 - x0 - 2, h - 2);
        ctx.lineWidth = 1;
      }
      const text = `${labelOf(f)} ${f.strand > 0 ? '→' : f.strand < 0 ? '←' : ''}`;
      const tw = ctx.measureText(text).width;
      if (tw + 8 < x1 - x0) {
        ctx.fillStyle = '#fff';
        ctx.textAlign = 'left';
        const tx = Math.max(x0 + 4, Math.min(x1 - tw - 4, LEFT + 4));
        ctx.fillText(text, tx, y + h / 2 + 4);
        ctx.textAlign = 'center';
      }
      hits.push({ x0, x1, y0: y, y1: y + h, f });
    }

  }

  let raf = 0;
  $effect(() => {
    void tick;
    void width;
    void left;
    void span;
    void app.selected;
    void app.hoverPos;
    void app.settings.geneticCode;
    void app.settings.labelBy;
    void app.settings.hiddenKinds.join();
    void app.settings.mergeGenes;
    void app.settings.theme;
    cancelAnimationFrame(raf);
    raf = requestAnimationFrame(draw);
  });

  onMount(() => {
    const ro = new ResizeObserver(() => (width = host.clientWidth));
    ro.observe(host);
    width = host.clientWidth;
    return () => ro.disconnect();
  });

  // ---- interaction ----
  let dragX = 0, dragC = 0, moved = false;
  function onDown(e: MouseEvent) {
    dragX = e.clientX;
    dragC = app.lensCenter;
    moved = false;
    const move = (ev: MouseEvent) => {
      const dx = unzoom(ev.clientX - dragX);
      if (Math.abs(dx) > 3) moved = true;
      if (moved) moveLens(dragC - dx / CELL);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener(
      'mouseup',
      (ev) => {
        window.removeEventListener('mousemove', move);
        if (!moved) {
          const r = canvas.getBoundingClientRect();
          const x = unzoom(ev.clientX - r.left), y = unzoom(ev.clientY - r.top);
          const h = hits.find((t) => x >= t.x0 && x <= t.x1 && y >= t.y0 && y <= t.y1);
          if (h) selectFeature(h.f.id);
        }
      },
      { once: true },
    );
  }
  function onWheel(e: WheelEvent) {
    e.preventDefault();
    const d = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : e.deltaY;
    moveLens(app.lensCenter + Math.sign(d) * Math.max(1, Math.abs(d / CELL) * 1.2));
  }
  function onMove(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    const x = unzoom(e.clientX - r.left), y = unzoom(e.clientY - r.top);
    const h = hits.find((t) => x >= t.x0 && x <= t.x1 && y >= t.y0 && y <= t.y1);
    if (h) {
      hover = { x, text: `${h.f.name}${h.f.locusTag && h.f.locusTag !== h.f.name ? ` · ${h.f.locusTag}` : ''}${h.f.product ? ` · ${h.f.product}` : ''} (${num(h.f.start + 1)}–${num(h.f.end)} ${strandSymbol(h.f.strand)})` };
    } else if (x > LEFT) {
      const pos = left + Math.floor((x - LEFT) / CELL);
      app.hoverPos = pos + 0.5;
      hover = { x, text: `Position ${num(pos + 1)}` };
    }
  }
  function step(d: number) {
    moveLens(app.lensCenter + d * Math.floor(span * 0.8));
  }
  function showInMain() {
    const half = Math.max(app.end - app.start, span * 1.5) / 2;
    setView(app.lensCenter - half, app.lensCenter + half);
    recordPlace();
  }

</script>

<div class="pane">
  <div class="bar">
    <strong>Sequence</strong>
    <span class="dim">{rec?.name}:{num(left + 1)}–{num(Math.min(rec?.length ?? 0, left + span))}</span>
    <span class="dim hint">the bases inside the shaded window of the view above · drag the window by its grip, drag or scroll here, or double-click a gene to jump to its first codon</span>
    <span class="sp"></span>
    {#if docked}<button class="sm" onclick={() => { app.settings.seqStripAlways = true; saveSettings(); }} title="Show the sequence always under the genome view, with the tables below it">Keep under the genome</button>
    {:else if app.settings.seqStripAlways && window.innerHeight < 860}<button class="sm" onclick={() => { app.settings.seqStripAlways = false; saveSettings(); }} title="Move the sequence into a tab of the tables, to give the space to the genome view">Move to a tab</button>{/if}
    <button class="sm" onclick={() => step(-1)} title="Move left">‹</button>
    <button class="sm" onclick={() => step(1)} title="Move right">›</button>
    <button class="sm" onclick={showInMain} title="Centre the main view on this window">Centre view here</button>
    <HelpButton id="locus-view" />
    <button class="sm icon" onclick={() => { app.settings.showSeqPane = false; saveSettings(); }} title="Hide the sequence pane (Settings to show it again)" aria-label="Hide the sequence pane">×</button>
  </div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="cv" bind:this={host} onwheel={onWheel} onmousemove={onMove} onmouseleave={() => { hover = null; app.hoverPos = null; }}>
    <canvas bind:this={canvas} onmousedown={onDown} aria-label="Sequence pane: six-frame translation and both DNA strands"></canvas>
    {#if hover}<div class="tip" style:left="{Math.min(hover.x + 12, width - 300)}px">{hover.text}</div>{/if}
  </div>
</div>

<style>
  .pane {
    border-top: 1px solid var(--line);
    background: var(--surface);
    flex: none;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 3px 10px;
    font-size: 12px;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
    overflow: hidden;
  }
  .dim {
    color: var(--ink-muted);
  }
  .hint {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sp {
    flex: 1;
  }
  .sm {
    height: 22px;
    padding: 0 8px;
    font-size: 12px;
  }
  .cv {
    position: relative;
    cursor: grab;
    user-select: none;
  }
  canvas {
    display: block;
  }
  .tip {
    position: absolute;
    top: -26px;
    pointer-events: none;
    background: var(--tip-bg);
    color: var(--tip-ink);
    font-size: 12px;
    padding: 3px 8px;
    border-radius: 5px;
    white-space: nowrap;
    max-width: 300px;
    overflow: hidden;
    text-overflow: ellipsis;
    z-index: 4;
  }
</style>
