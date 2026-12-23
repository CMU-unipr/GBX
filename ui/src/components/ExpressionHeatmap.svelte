<script lang="ts">
  // Expression of the selected genes in every sample, side by side.
  import { onMount } from 'svelte';
  import { rna, conditionColor, normalizedAll, UNIT_LABEL } from '../lib/samples.svelte';
  import { picks } from '../lib/selection.svelte';
  import { exportPlot } from '../lib/figure';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let dialog: HTMLDialogElement;
  let svg = $state<SVGSVGElement>();
  let mode = $state<'z' | 'log'>('z');
  onMount(() => dialog.showModal());

  const MAX = 60;
  const data = $derived.by(() => {
    const c = rna.counts;
    if (!c) return null;
    const rows = [...new Set(picks.ids.map((id) => c.row.get(id)).filter((r): r is number => r !== undefined))];
    const order = c.samples.map((s, j) => ({ j, name: rna.samples.find((x) => x.id === s.id)?.name ?? s.name, cond: rna.samples.find((x) => x.id === s.id)?.condition ?? '' })).sort((a, b) => a.cond.localeCompare(b.cond) || a.j - b.j);
    const norm = normalizedAll(c.counts, c.features.map((f) => f.length), 'norm');
    const genes = rows.slice(0, MAX).map((r) => {
      const lg = order.map((o) => Math.log2(norm[o.j][r] + 1));
      const mean = lg.reduce((a, b) => a + b, 0) / lg.length, sd = Math.sqrt(lg.reduce((a, b) => a + (b - mean) ** 2, 0) / Math.max(1, lg.length - 1));
      return { f: c.features[r], lg, z: lg.map((v) => (sd > 1e-9 ? (v - mean) / sd : 0)), raw: order.map((o) => norm[o.j][r]) };
    });
    return { order, genes, total: rows.length };
  });
  const maxLog = $derived(Math.max(1, ...(data?.genes ?? []).flatMap((g) => g.lg)));
  // blue - white - red for z-scores; white to teal for log values
  function color(g: { lg: number[]; z: number[] }, j: number) {
    if (mode === 'z') {
      const t = Math.max(-2, Math.min(2, g.z[j])) / 2, u = Math.abs(t);
      // white to red (192, 57, 43) above the mean, white to blue (37, 99, 168) below
      const to = t >= 0 ? [192, 57, 43] : [37, 99, 168];
      return `rgb(${to.map((v) => Math.round(255 - (255 - v) * u)).join(',')})`;
    }
    const t = g.lg[j] / maxLog;
    return `rgb(${Math.round(255 - 241 * t)},${Math.round(255 - 131 * t)},${Math.round(255 - 132 * t)})`;
  }
  const cw = $derived(Math.max(22, Math.min(46, 560 / Math.max(1, data?.order.length ?? 1)))), ch = 18, left = 150, top = 96;
  const W = $derived(left + (data?.order.length ?? 0) * cw + 130), H = $derived(top + (data?.genes.length ?? 0) * ch + 16);
</script>

<dialog bind:this={dialog} onclose={onclose} aria-labelledby="gbx-hm-title">
  <header>
    <h2 id="gbx-hm-title">Expression of the selected genes</h2>
    <HelpButton id="expression-heatmap" />
  </header>
  {#if !data?.genes.length}
    <p class="hint">Tick some genes in the Genes list (or Ctrl/⌘-click them in the view), then open this plot again. RNA-seq samples are needed.</p>
  {:else}
    <div class="opts">
      <label><input type="radio" bind:group={mode} value="z" /> Compared with the gene's own mean (z-score)</label>
      <label><input type="radio" bind:group={mode} value="log" /> Level (log2 of normalised counts)</label>
      <span class="sp"></span>
      {#if data.total > MAX}<span class="dim">the first {MAX} of {num(data.total)} genes</span>{/if}
    </div>
    <div class="plot">
      <svg bind:this={svg} viewBox="0 0 {W} {H}" width={W} height={H} role="img" aria-label="Heatmap of {data.genes.length} genes in {data.order.length} samples" font-family="system-ui, sans-serif">
        {#each data.order as o, j (o.j)}
          <rect x={left + j * cw} y={top - 12} width={cw - 1} height="6" fill={conditionColor(o.cond)} />
          <text x={left + j * cw + cw / 2} y={top - 16} font-size="10.5" fill="currentColor" transform="rotate(-50 {left + j * cw + cw / 2} {top - 16})">{o.name}</text>
        {/each}
        {#each data.genes as g, i (g.f.id)}
          <text x={left - 6} y={top + i * ch + 13} font-size="11" text-anchor="end" fill="currentColor">{g.f.name && g.f.name !== g.f.label ? `${g.f.name} ` : ''}{g.f.label}</text>
          {#each data.order as o, j (o.j)}
            <rect x={left + j * cw} y={top + i * ch} width={cw - 1} height={ch - 1} fill={color(g, j)}><title>{g.f.label} in {o.name} ({o.cond}): {num(Math.round(g.raw[j]))} normalised reads{mode === 'z' ? `, z = ${g.z[j].toFixed(2)}` : ''}</title></rect>
          {/each}
        {/each}
        <g transform="translate({left + data.order.length * cw + 16} {top})" font-size="10.5" fill="currentColor">
          {#if mode === 'z'}
            {#each [2, 1, 0, -1, -2] as v, k (v)}<rect x="0" y={k * 14} width="14" height="13" fill={color({ lg: [], z: [v] }, 0)} stroke="#ccd" stroke-width="0.5" /><text x="20" y={k * 14 + 10}>{v > 0 ? `+${v}` : v}{v === 2 ? ' above its mean' : v === -2 ? ' below' : ''}</text>{/each}
          {:else}
            {#each [1, 0.5, 0] as v, k (v)}<rect x="0" y={k * 14} width="14" height="13" fill="rgb({Math.round(255 - 241 * v)},{Math.round(255 - 131 * v)},{Math.round(255 - 132 * v)})" stroke="#ccd" stroke-width="0.5" /><text x="20" y={k * 14 + 10}>{num(Math.round(2 ** (maxLog * v) - 1))} reads</text>{/each}
          {/if}
        </g>
      </svg>
    </div>
    <p class="hint">{UNIT_LABEL.norm}. Samples are grouped by condition (coloured bar). In the z-score view each row is one gene compared with itself: red = more than its mean, blue = less; do not compare colours between rows.</p>
  {/if}
  <footer>
    <button onclick={() => exportPlot(svg, 'expression_selected_genes', 'svg')} disabled={!data?.genes.length}>Save SVG</button>
    <button onclick={() => exportPlot(svg, 'expression_selected_genes', 'png')} disabled={!data?.genes.length}>Save PNG</button>
    <span class="sp"></span>
    <button class="primary" onclick={() => dialog.close()}>Close</button>
  </footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(980px, calc(100 * var(--vw, 1vw) - 28px)); max-height: calc(100 * var(--vh, 1vh) - 28px); padding: 14px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); display: flex; flex-direction: column; }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, .opts, footer { display: flex; align-items: center; gap: 10px; }
  header { justify-content: space-between; }
  h2 { font-size: 15px; margin: 0; }
  .hint { margin: 6px 0 8px; color: var(--ink-muted); font-size: 12.5px; line-height: 1.4; }
  .opts { font-size: 12.5px; flex-wrap: wrap; margin: 8px 0; }
  .plot { overflow: auto; border: 1px solid var(--line); border-radius: 8px; padding: 6px; min-height: 120px; }
  .dim { color: var(--ink-muted); }
  .sp { flex: 1; }
  footer { margin-top: 8px; }
</style>
