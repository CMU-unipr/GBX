<script lang="ts">
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app, currentRecord, recordPlace, setView } from '../lib/store.svelte';
  import { bp } from '../lib/format';

  const H = 46;
  let host: HTMLDivElement;
  let canvas: HTMLCanvasElement;
  let width = $state(800);
  let density = $state<{ key: string; forward: number[]; reverse: number[] } | null>(null);
  let dragging = false;
  let grabOffset = 0;

  $effect(() => {
    const g = app.genome;
    const rec = currentRecord();
    const bins = Math.max(50, Math.floor(width / 2));
    if (!g || !rec) return;
    const key = `${g.id}:${app.record}:${bins}`;
    if (density?.key === key) return;
    call<{ forward: number[]; reverse: number[] }>('get_density', { genomeId: g.id, record: app.record, bins }).then((d) => {
      density = { key, ...d };
    });
  });

  $effect(() => {
    void app.start; void app.end; void density; void width; void app.settings.theme;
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
    const mid = H / 2;
    // density bars: forward above, reverse below
    if (density) {
      const n = density.forward.length;
      const max = Math.max(1, ...density.forward, ...density.reverse);
      const bw = width / n;
      ctx.fillStyle = v('--density');
      for (let i = 0; i < n; i++) {
        const hf = (density.forward[i] / max) * (mid - 5);
        const hr = (density.reverse[i] / max) * (mid - 5);
        if (hf > 0) ctx.fillRect(i * bw, mid - 1 - hf, Math.max(1, bw - 0.5), hf);
        if (hr > 0) ctx.fillRect(i * bw, mid + 1, Math.max(1, bw - 0.5), hr);
      }
    }
    ctx.strokeStyle = v('--ink-faint');
    ctx.beginPath();
    ctx.moveTo(0, mid + 0.5);
    ctx.lineTo(width, mid + 0.5);
    ctx.stroke();
    // viewport window
    const x0 = (app.start / rec.length) * width;
    const x1 = Math.max(x0 + 3, (app.end / rec.length) * width);
    ctx.fillStyle = v('--accent');
    ctx.globalAlpha = 0.16;
    ctx.fillRect(x0, 1, x1 - x0, H - 2);
    ctx.globalAlpha = 1;
    ctx.strokeStyle = v('--accent');
    ctx.lineWidth = 1.5;
    ctx.strokeRect(Math.round(x0) + 0.75, 1.75, Math.max(2, Math.round(x1 - x0) - 1.5), H - 3.5);
    ctx.lineWidth = 1;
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
  <canvas bind:this={canvas} onmousedown={onDown} aria-label="Panoramica del contig: trascina il riquadro per spostarti"></canvas>
  {#if currentRecord()}
    <span class="len">{bp(currentRecord()!.length)}</span>
  {/if}
</div>

<style>
  .overview {
    position: relative;
    height: 46px;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    cursor: pointer;
  }
  canvas {
    display: block;
  }
  .len {
    position: absolute;
    right: 8px;
    top: 3px;
    font-size: 11px;
    color: var(--ink-muted);
    pointer-events: none;
    background: var(--panel);
    padding: 0 4px;
    border-radius: 3px;
  }
</style>
