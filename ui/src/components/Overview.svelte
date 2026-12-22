<script lang="ts">
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app, currentRecord, recordPlace, setView } from '../lib/store.svelte';
  import { bp, num } from '../lib/format';
  import { kindStyle } from '../lib/colors';
  import type { FeatureLite } from '../lib/types';

  // The whole contig in one strip: scale, then genes of the + strand above the
  // line and of the − strand below. Few genes: each one is drawn; many: a histogram.
  const H = 52;
  const TOP = 15; // scale row
  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(800);
  let density = $state<{ key: string; bins: number; forward: number[]; reverse: number[]; genes: FeatureLite[] | null } | null>(null);
  let hover = $state<{ x: number; pos: number } | null>(null);
  let dragging = $state(false);
  let grabOffset = 0;

  $effect(() => {
    const g = app.genome;
    const rec = currentRecord();
    const bins = Math.max(50, Math.floor(width / 4));
    if (!g || !rec) return;
    const key = `${g.id}:${app.record}:${bins}:${app.version}`;
    if (density?.key === key) return;
    const index = app.record;
    const isCurrent = () => app.genome?.id === g.id && app.record === index;
    (async () => {
      const d = await call<{ forward: number[]; reverse: number[] }>('get_density', { genomeId: g.id, record: index, bins });
      const n = [...d.forward, ...d.reverse].reduce((a, b) => a + b, 0);
      let genes: FeatureLite[] | null = null;
      if (n > 0 && n <= width / 5) {
        const r = await call<{ features: FeatureLite[] }>('get_features', { genomeId: g.id, record: index, start: 0, end: rec.length });
        genes = r.features.filter((f) => f.kind !== 'source' && !(f.kind === 'gene' && f.hasChild));
      }
      if (isCurrent()) density = { key, bins, ...d, genes };
    })().catch(() => {});
  });

  $effect(() => {
    void app.start; void app.end; void density; void width; void app.settings.theme; void app.selected; void app.lensCenter;
    draw();
  });

  function draw() {
    const rec = currentRecord();
    if (!canvas || !rec) return;
    const ctx = canvas.getContext('2d')!;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = Math.round(width * dpr);
    canvas.height = Math.round(H * dpr);
    canvas.style.width = `${width}px`;
    canvas.style.height = `${H}px`;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const cs = getComputedStyle(host);
    const v = (n: string) => cs.getPropertyValue(n).trim();
    ctx.clearRect(0, 0, width, H);
    const mid = Math.round((TOP + H) / 2);
    const half = mid - TOP - 2;
    const X = (p: number) => (p / rec.length) * width;
    // scale
    ctx.font = '10.5px "Inter", system-ui, sans-serif';
    ctx.textBaseline = 'alphabetic';
    ctx.fillStyle = v('--ink-muted');
    ctx.strokeStyle = v('--ink-faint');
    const raw = rec.length / Math.max(2, width / 130);
    const mag = 10 ** Math.floor(Math.log10(raw));
    const step = Math.max(1, [1, 2, 5, 10].map((k) => k * mag).find((k) => k >= raw) ?? raw);
    for (let p = step; p < rec.length; p += step) {
      const x = Math.round(X(p)) + 0.5;
      ctx.beginPath();
      ctx.moveTo(x, TOP - 3);
      ctx.lineTo(x, TOP);
      ctx.stroke();
      const t = bp(p);
      const tw = ctx.measureText(t).width;
      if (x - tw / 2 > 300 && x + tw / 2 < width - 6) ctx.fillText(t, x - tw / 2, 10);
    }
    if (density?.genes) {
      for (const f of density.genes) {
        if (f.wraps) continue;
        const x = X(f.start), w = Math.max(2, X(f.end) - x - 0.5);
        ctx.fillStyle = kindStyle(f.kind).fill;
        ctx.globalAlpha = f.id === app.selected ? 1 : 0.6;
        ctx.fillRect(x, f.strand < 0 ? mid + 3 : mid - 3 - (half - 5), w, half - 5);
      }
      ctx.globalAlpha = 1;
    } else if (density) {
      const n = density.forward.length;
      let max = 1;
      for (let i = 0; i < n; i++) max = Math.max(max, density.forward[i], density.reverse[i]);
      const bw = width / n;
      ctx.fillStyle = v('--density');
      for (let i = 0; i < n; i++) {
        const hf = (density.forward[i] / max) * half;
        const hr = (density.reverse[i] / max) * half;
        if (hf > 0) ctx.fillRect(i * bw, mid - hf, bw - 0.5, hf);
        if (hr > 0) ctx.fillRect(i * bw, mid + 1, bw - 0.5, hr);
      }
    }
    ctx.beginPath();
    ctx.moveTo(0, mid + 0.5);
    ctx.lineTo(width, mid + 0.5);
    ctx.stroke();
    // the part shown in the view below
    const x0 = X(app.start);
    const x1 = Math.max(x0 + 4, X(app.end));
    ctx.fillStyle = v('--accent');
    ctx.globalAlpha = 0.16;
    ctx.fillRect(x0, TOP, x1 - x0, H - TOP - 1);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = v('--accent');
    ctx.lineWidth = 1.5;
    ctx.strokeRect(Math.round(x0) + 0.75, TOP + 0.75, Math.max(2, Math.round(x1 - x0) - 1.5), H - TOP - 2.5);
    ctx.lineWidth = 1;
  }

  function onHover(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    hover = { x: ((e.clientX - r.left) / r.width) * width, pos: Math.max(0, posFromEvent(e)) };
  }

  function posFromEvent(e: MouseEvent) {
    const r = canvas.getBoundingClientRect();
    const rec = currentRecord()!;
    return ((e.clientX - r.left) / r.width) * rec.length;
  }

  function onDown(e: MouseEvent) {
    const rec = currentRecord();
    if (!rec) return;
    const p = posFromEvent(e);
    const span = app.end - app.start;
    if (p >= app.start && p <= app.end) grabOffset = p - app.start;
    else {
      grabOffset = span / 2;
      setView(p - grabOffset, p - grabOffset + span);
    }
    dragging = true;
    const move = (ev: MouseEvent) => {
      if (!dragging) return;
      const q = posFromEvent(ev);
      setView(q - grabOffset, q - grabOffset + span);
    };
    window.addEventListener('mousemove', move);
    window.addEventListener(
      'mouseup',
      () => {
        dragging = false;
        window.removeEventListener('mousemove', move);
        recordPlace();
      },
      { once: true },
    );
  }

  onMount(() => {
    const ro = new ResizeObserver(() => (width = Math.max(100, host.clientWidth)));
    ro.observe(host);
    return () => ro.disconnect();
  });
</script>

<div class="overview" bind:this={host}>
  <canvas bind:this={canvas} onmousedown={onDown} onmousemove={onHover} onmouseleave={() => (hover = null)} aria-label="Map of the whole contig: genes of the + strand above the line, of the − strand below; the box is the part shown in the view, drag it to move"></canvas>
  {#if currentRecord()}
    <span class="cap"><b>Whole sequence</b> {bp(currentRecord()!.length)} · {density?.genes ? 'each block is a gene' : 'taller = more genes'} · + above, − below</span>
  {/if}
  {#if hover && !dragging}
    <span class="tip" style:left="{Math.max(4, Math.min(hover.x + 10, width - 260))}px">{num(Math.floor(hover.pos) + 1)} · click to go there, or drag the box</span>
  {/if}
</div>

<style>
  .overview {
    position: relative;
    height: 52px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    cursor: pointer;
  }
  canvas {
    display: block;
  }
  .cap {
    position: absolute;
    left: 6px;
    top: 0;
    font-size: 10.5px;
    line-height: 14px;
    color: var(--ink-muted);
    pointer-events: none;
    white-space: nowrap;
  }
  .tip {
    position: absolute;
    top: 18px;
    z-index: 4;
    pointer-events: none;
    background: var(--tip-bg);
    color: var(--tip-ink);
    font-size: 12px;
    padding: 2px 7px;
    border-radius: 5px;
    white-space: nowrap;
  }
</style>
