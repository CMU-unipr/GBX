<script lang="ts">
  import { unzoom } from '../lib/ui-scale.svelte';
  // Circular map of a record: genes by strand, GC content and GC skew,
  // optionally genes coloured by fold change.
  import { app, recordPlace, setView, showRecord } from '../lib/store.svelte';
  import { call } from '../lib/api';
  import { kindStyle } from '../lib/colors';
  import { bp, num, dec } from '../lib/format';
  import { currentDe, rna } from '../lib/samples.svelte';
  import { exportPlot, slug } from '../lib/figure';
  import type { TableRow } from '../lib/types';
  import HelpButton from './HelpButton.svelte';

  let rows = $state<TableRow[]>([]);
  let rowsKey = '';
  let gc = $state<{ record: number; gc: number[]; skew: number[]; mean: number } | null>(null);
  let gcKey = '';
  let colorBy = $state<'type' | 'lfc'>('type');
  let svgEl = $state<SVGSVGElement>();
  let hover = $state<{ x: number; y: number; text: string } | null>(null);
  const contrast = $derived(currentDe());
  const BINS = 720;

  const rec = $derived(app.genome?.records[app.record]);
  $effect(() => {
    const g = app.genome;
    if (!g) return;
    const key = `${g.id}:${app.version}`;
    if (key === rowsKey) return;
    rowsKey = key;
    call<TableRow[]>('list_features', { genomeId: g.id }).then((r) => (rows = r));
  });
  $effect(() => {
    const g = app.genome;
    const r = rec;
    if (!g || !r || !r.hasSequence) return;
    const key = `${g.id}:${r.index}`;
    if (key === gcKey) return;
    gcKey = key;
    gc = null;
    call<{ gc: number[]; skew: number[]; mean: number }>('get_gc', { genomeId: g.id, record: r.index, start: 0, end: r.length, bins: Math.min(BINS, Math.max(10, Math.floor(r.length / 50))) }).then((x) => (gc = { record: r.index, ...x }));
  });

  const S = 620, C = S / 2;
  const R_OUT = 270, R_PLUS = 248, R_MINUS = 228, R_GC = 196, R_SKEW = 150;
  const genes = $derived(
    rows.filter((x) => x.record === app.record && x.kind !== 'source' && !(app.settings.mergeGenes && x.kind === 'gene' && x.hasChild) && !app.settings.hiddenKinds.includes(x.kind)),
  );
  const len = $derived(rec?.length ?? 1);
  const ang = (pos: number) => (pos / len) * Math.PI * 2 - Math.PI / 2;
  const pt = (r: number, a: number) => [C + r * Math.cos(a), C + r * Math.sin(a)];
  function arc(r0: number, r1: number, s: number, e: number): string {
    const a0 = ang(s), a1 = ang(Math.max(e, s + len / 2000));
    const large = a1 - a0 > Math.PI ? 1 : 0;
    const [x0, y0] = pt(r1, a0), [x1, y1] = pt(r1, a1), [x2, y2] = pt(r0, a1), [x3, y3] = pt(r0, a0);
    return `M${x0},${y0} A${r1},${r1} 0 ${large} 1 ${x1},${y1} L${x2},${y2} A${r0},${r0} 0 ${large} 0 ${x3},${y3} Z`;
  }

  // fold change of each gene from the Differential expression tab
  const lfcOf = $derived.by(() => {
    const m = new Map<number, number>();
    const d = contrast;
    if (!d) return m;
    d.featureIds.forEach((id, i) => {
      const g = d.genes[i];
      if (g.padj !== null && g.padj < rna.fdr) m.set(id, g.log2fc);
    });
    return m;
  });
  function fill(x: TableRow): string {
    if (colorBy === 'lfc') {
      const v = lfcOf.get(x.id);
      if (v === undefined) return 'var(--map-quiet)';
      const t = Math.min(1, Math.abs(v) / 3);
      return v > 0 ? `rgba(214, 75, 58, ${0.35 + t * 0.65})` : `rgba(47, 115, 192, ${0.35 + t * 0.65})`;
    }
    return kindStyle(x.kind).fill;
  }

  const ticks = $derived.by(() => {
    const steps = [1e3, 2e3, 5e3, 1e4, 2e4, 5e4, 1e5, 2e5, 5e5, 1e6];
    const step = steps.find((s) => len / s <= 24) ?? 1e6;
    const out: number[] = [];
    for (let p = 0; p < len; p += step) out.push(p);
    return out;
  });

  /** Bars outward (values above `center`) or inward (below) from the circle of radius `base`. */
  function band(arr: number[], base: number, width: number, scale: number, center: number, outward: boolean, skip: (i: number) => boolean): string {
    const n = arr.length;
    const segs: string[] = [];
    for (let i = 0; i < n; i++) {
      if (skip(i)) continue;
      const v = arr[i] - center;
      if (outward ? v <= 0 : v >= 0) continue;
      const h = (Math.abs(v) / scale) * width;
      const s = (i / n) * len, e = ((i + 1) / n) * len;
      segs.push(outward ? arc(base, base + h, s, e) : arc(base - h, base, s, e));
    }
    return segs.join(' ');
  }
  const gcPath = $derived.by(() => {
    const g = gc;
    if (!g || g.record !== app.record) return { pos: '', neg: '', skewPos: '', skewNeg: '' };
    const vals = g.gc.filter((v) => v >= 0);
    const dev = Math.max(0.02, ...vals.map((v) => Math.abs(v - g.mean)));
    const sk = Math.max(0.02, ...g.skew.map(Math.abs));
    const missing = (i: number) => g.gc[i] < 0;
    return {
      pos: band(g.gc, R_GC, 22, dev, g.mean, true, missing),
      neg: band(g.gc, R_GC, 22, dev, g.mean, false, missing),
      skewPos: band(g.skew, R_SKEW, 22, sk, 0, true, missing),
      skewNeg: band(g.skew, R_SKEW, 22, sk, 0, false, missing),
    };
  });

  // summary of the sequence, with the replication origin/terminus estimated from the cumulative GC skew
  const stats = $derived.by(() => {
    const plus = genes.filter((x) => x.strand > 0).length;
    const minus = genes.filter((x) => x.strand < 0).length;
    const cds = genes.filter((x) => x.kind === 'CDS');
    let covered = 0, last = -1;
    for (const x of [...cds].sort((a, b) => a.start - b.start)) {
      const a = Math.max(x.start, last);
      if (x.end > a) covered += x.end - a;
      last = Math.max(last, x.end);
    }
    let ori: number | null = null, ter: number | null = null, amp = 0;
    const g = gc;
    // only meaningful on complete circular chromosomes (not plasmids or contigs)
    if (g && g.record === app.record && g.skew.length > 20 && rec?.circular && len >= 500_000) {
      let c = 0, mn = Infinity, mx = -Infinity, imn = 0, imx = 0;
      g.skew.forEach((v, i) => {
        if (g.gc[i] < 0) return;
        c += v;
        if (c < mn) { mn = c; imn = i; }
        if (c > mx) { mx = c; imx = i; }
      });
      const n = g.skew.length;
      ori = Math.round(((imn + 0.5) / n) * len);
      ter = Math.round(((imx + 0.5) / n) * len);
      amp = mx - mn;
    }
    return { plus, minus, cds: cds.length, density: len ? covered / len : 0, ori, ter, amp };
  });
  function goTo(pos: number) {
    const span = app.end - app.start;
    setView(pos - span / 2, pos + span / 2);
    app.lensCenter = pos;
    recordPlace();
  }

  const viewArc = $derived(rec ? arc(R_OUT - 4, R_OUT + 8, app.start, app.end) : '');

  function posFromEvent(e: MouseEvent): { pos: number; r: number } | null {
    if (!svgEl) return null;
    const b = svgEl.getBoundingClientRect();
    const x = ((e.clientX - b.left) / b.width) * S - C;
    const y = ((e.clientY - b.top) / b.height) * S - C;
    let a = Math.atan2(y, x) + Math.PI / 2;
    if (a < 0) a += Math.PI * 2;
    return { pos: (a / (Math.PI * 2)) * len, r: Math.hypot(x, y) };
  }
  function onClick(e: MouseEvent) {
    const p = posFromEvent(e);
    if (!p || p.r < 100 || p.r > R_OUT + 20) return;
    const span = app.end - app.start;
    setView(p.pos - span / 2, p.pos + span / 2);
    app.lensCenter = Math.floor(p.pos);
    recordPlace();
  }
  function onMove(e: MouseEvent) {
    const p = posFromEvent(e);
    if (!p || p.r < 100 || p.r > R_OUT + 20) {
      hover = null;
      return;
    }
    const b = svgEl!.getBoundingClientRect();
    const strand = p.r > R_PLUS - 10 ? 1 : p.r > R_MINUS - 10 ? -1 : 0;
    const g = strand ? genes.find((x) => x.strand === strand && x.start <= p.pos && x.end >= p.pos) : undefined;
    hover = { x: unzoom(e.clientX - b.left), y: unzoom(e.clientY - b.top), text: g ? `${g.locusTag || g.name}${g.product ? ` · ${g.product}` : ''}` : `${num(Math.floor(p.pos) + 1)} bp` };
  }
</script>

<section class="mp" aria-label="Genome map">
  <div class="toolbar">
    {#if (app.genome?.records.length ?? 0) > 1}
      <select value={app.record} onchange={(e) => { showRecord(Number((e.target as HTMLSelectElement).value)); recordPlace(); }} aria-label="Contig">
        {#each app.genome?.records ?? [] as r (r.index)}<option value={r.index}>{r.name} ({bp(r.length)})</option>{/each}
      </select>
    {/if}
    <label>Colour genes by
      <select bind:value={colorBy}>
        <option value="type">feature type</option>
        <option value="lfc" disabled={!contrast}>fold change{contrast ? ` (${contrast.b} vs ${contrast.a})` : ' (run the test first)'}</option>
      </select>
    </label>
    <span class="sp"></span>
    <button onclick={() => exportPlot(svgEl, `${slug(rec?.name ?? 'map')}_map`, 'svg')}>SVG</button>
    <button onclick={() => exportPlot(svgEl, `${slug(rec?.name ?? 'map')}_map`, 'png')}>PNG</button>
    <HelpButton id="genome-map" label="How to read the map" />
  </div>
  <div class="wrap">
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="svgbox" onmouseleave={() => (hover = null)}>
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <svg bind:this={svgEl} viewBox="0 0 {S} {S}" role="img" aria-label="Circular map of {rec?.name}" onclick={onClick} onmousemove={onMove}>
        <circle cx={C} cy={C} r={R_OUT} class="ring" />
        {#each ticks as t (t)}
          {@const [x0, y0] = pt(R_OUT, ang(t))}
          {@const [x1, y1] = pt(R_OUT + 6, ang(t))}
          {@const [xt, yt] = pt(R_OUT + 18, ang(t))}
          <line x1={x0} y1={y0} x2={x1} y2={y1} class="tickl" />
          <text x={xt} y={yt + 3} text-anchor="middle" class="tick">{t >= 1e6 ? `${dec(t / 1e6, 1)} Mb` : `${num(t / 1e3)} kb`}</text>
        {/each}
        <circle cx={C} cy={C} r={R_PLUS - 7} class="guide" />
        <circle cx={C} cy={C} r={R_MINUS - 7} class="guide" />
        {#each genes as x (x.id)}
          {#if x.strand >= 0}
            <path d={arc(R_PLUS - 7, R_PLUS + 7, x.start, x.end)} fill={fill(x)} />
          {:else}
            <path d={arc(R_MINUS - 7, R_MINUS + 7, x.start, x.end)} fill={fill(x)} />
          {/if}
        {/each}
        <circle cx={C} cy={C} r={R_GC} class="guide" />
        <path d={gcPath.pos} class="gcpos" />
        <path d={gcPath.neg} class="gcneg" />
        <circle cx={C} cy={C} r={R_SKEW} class="guide" />
        <path d={gcPath.skewPos} class="skpos" />
        <path d={gcPath.skewNeg} class="skneg" />
        <path d={viewArc} class="view" />
        <text x={C} y={C - 14} text-anchor="middle" class="title">{rec?.name}</text>
        <text x={C} y={C + 6} text-anchor="middle" class="sub">{bp(len)}{rec?.circular ? ' · circular' : ' · linear'}</text>
        {#if gc}<text x={C} y={C + 24} text-anchor="middle" class="sub">GC {dec(gc.mean * 100, 1)}%</text>{/if}
      </svg>
      {#if hover}<div class="tip" style:left="{hover.x + 12}px" style:top="{hover.y + 12}px">{hover.text}</div>{/if}
    </div>
    <div class="legend">
      <p><b>Rings, from outside:</b></p>
      <ol>
        <li>Position (outer scale); the highlighted arc is the part shown in the main view. Click anywhere to go there.</li>
        <li>Genes on the + strand.</li>
        <li>Genes on the − strand.</li>
        <li>GC content: outward (purple) above the average, inward below it.</li>
        <li>GC skew (G−C)/(G+C): green outward = more G, pink inward = more C. On many bacterial chromosomes it changes sign at the origin and at the terminus of replication.</li>
      </ol>
      {#if colorBy === 'lfc'}<p>Genes are coloured by log2 fold change of significant genes: red higher, blue lower in {contrast?.b}; grey = not significant.</p>{/if}
    </div>
    <div class="legend stats">
      <p><b>This sequence</b></p>
      <dl>
        <dt>Length</dt><dd>{bp(len)} ({rec?.circular ? 'circular' : 'linear'})</dd>
        {#if gc}<dt>GC content</dt><dd>{dec(gc.mean * 100, 1)}%</dd>{/if}
        <dt>Features drawn</dt><dd>{num(stats.plus)} on +, {num(stats.minus)} on −</dd>
        <dt>Protein-coding genes</dt><dd>{num(stats.cds)}, covering {dec(stats.density * 100, 0)}% of the sequence</dd>
        {#if stats.ori === null}
          <dt>Origin of replication</dt><dd>not estimated (only for complete circular sequences of at least 500 kb)</dd>
        {:else if stats.ter !== null}
          <dt>Cumulative GC skew minimum</dt><dd><button class="link" onclick={() => goTo(stats.ori!)}>{num(stats.ori + 1)}</button> – probable origin of replication</dd>
          <dt>Cumulative GC skew maximum</dt><dd><button class="link" onclick={() => goTo(stats.ter!)}>{num(stats.ter + 1)}</button> – probable terminus</dd>
        {/if}
      </dl>
      <p class="hint">Bacterial genomes usually have 85–90% of their sequence coding for proteins; much less suggests a missing or partial annotation. The origin and terminus estimate (where the GC skew changes sign) is reliable only for complete circular chromosomes; ignore it for plasmids, contigs and draft assemblies. Confirm with the position of <i>dnaA</i>, normally next to the origin.</p>
    </div>
  </div>
</section>

<style>
  .mp {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    --map-quiet: color-mix(in oklab, var(--ink-muted) 35%, transparent);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 10px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
    font-size: 12.5px;
  }
  .toolbar label {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .sp {
    flex: 1;
  }
  .wrap {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, auto) minmax(240px, 1fr) minmax(240px, 1fr);
    gap: 16px;
    padding: 8px 14px;
    overflow: auto;
  }
  .svgbox {
    position: relative;
    height: 100%;
    min-height: 260px;
    aspect-ratio: 1;
  }
  svg {
    width: 100%;
    height: 100%;
    cursor: crosshair;
  }
  .ring {
    fill: none;
    stroke: var(--ink-muted);
  }
  .guide {
    fill: none;
    stroke: var(--line);
  }
  .tickl {
    stroke: var(--ink-muted);
  }
  .tick {
    font-size: 11.5px;
    fill: var(--ink-muted);
  }
  .title {
    font-size: 15px;
    font-weight: 700;
    fill: var(--ink);
  }
  .sub {
    font-size: 12px;
    fill: var(--ink-muted);
  }
  .gcpos {
    fill: #7c5cc4;
    opacity: 0.8;
  }
  .gcneg {
    fill: #7c5cc4;
    opacity: 0.4;
  }
  .skpos {
    fill: #2e9d5b;
    opacity: 0.75;
  }
  .skneg {
    fill: #c2417a;
    opacity: 0.75;
  }
  .view {
    fill: var(--accent);
    opacity: 0.35;
  }
  .legend {
    font-size: 13px;
    line-height: 1.5;
    max-width: 52ch;
  }
  .stats dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 3px 12px;
    margin: 0 0 8px;
  }
  .stats dt {
    color: var(--ink-muted);
  }
  .stats dd {
    margin: 0;
  }
  .hint {
    color: var(--ink-muted);
    font-size: 12px;
  }
  @media (max-width: 1300px) {
    .wrap {
      grid-template-columns: minmax(0, auto) minmax(220px, 1fr);
    }
    .stats {
      grid-column: 2;
    }
  }
  .legend ol {
    padding-left: 18px;
  }
  .tip {
    position: absolute;
    pointer-events: none;
    background: var(--tip-bg);
    color: var(--tip-ink);
    padding: 4px 8px;
    border-radius: 5px;
    font-size: 12px;
    max-width: 280px;
    z-index: 3;
  }
</style>
