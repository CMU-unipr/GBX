<script lang="ts">
  import { unzoom } from '../lib/ui-scale.svelte';
  // on a short panel the explanations fold behind a 'details' link, so the gene table keeps its rows
  let panelH = $state(600);
  let showMore = $state(false);
  const compact = $derived(panelH < 460);
  // Differential expression between two conditions, with MA and volcano plots.
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { saveText } from '../lib/api';
  import { num, dec, foldWords } from '../lib/format';
  import { rna, currentDe, currentDeError, conditions, conditionColor, runDe, defaultComparison, checkR, logNormalized } from '../lib/samples.svelte';
  import HelpButton from './HelpButton.svelte';
  import StandQuip from './StandQuip.svelte';
  import { exportPlot, slug } from '../lib/figure';
  import { tick } from 'svelte';
  let svgEl = $state<SVGSVGElement>();

  const conds = $derived(conditions());
  const done = $derived(rna.samples.filter((s) => s.status === 'done'));
  const selectedSamples = $derived(rna.samples.filter((s) => s.condition === rna.deA || s.condition === rna.deB));
  const pendingSamples = $derived(selectedSamples.some((s) => s.status === 'running'));
  const failedSamples = $derived(selectedSamples.filter((s) => s.status === 'failed'));
  const nA = $derived(done.filter((s) => s.condition === rna.deA).length);
  const nB = $derived(done.filter((s) => s.condition === rna.deB).length);

  $effect(() => {
    void conds.join();
    defaultComparison();
  });

  // run automatically when the inputs change and counts are ready
  $effect(() => {
    void rna.deA;
    void rna.deB;
    void rna.fdr;
    void rna.library;
    void rna.deMethod;
    void rna.samples.map((s) => s.condition + s.status).join();
    if (rna.counts && rna.deA && rna.deB && rna.deA !== rna.deB && nA && nB) runDe();
  });

  const res = $derived(currentDe());
  const error = $derived(currentDeError());

  interface Row {
    id: number;
    label: string;
    name: string;
    product: string;
    baseMean: number;
    meanA: number;
    meanB: number;
    lfc: number;
    padj: number | null;
    pvalue: number | null;
    shrunk: number | null;
  }

  const rows = $derived.by((): Row[] => {
    const d = res;
    const c = rna.counts;
    if (!d || !c) return [];
    return d.featureIds.map((id, i) => {
      const index = c.row.get(id);
      const f = index === undefined ? undefined : c.features[index];
      const g = d.genes[i];
      return { id, label: f?.label ?? String(id), name: f?.name ?? '', product: f?.product ?? '', baseMean: g.baseMean, meanA: g.meanA, meanB: g.meanB, lfc: g.log2fc, padj: g.padj, pvalue: g.pvalue, shrunk: g.shrunkLfc ?? null };
    });
  });

  const sig = (r: Row) => res?.tested && r.padj !== null && r.padj < rna.fdr;
  const up = $derived(rows.filter((r) => sig(r) && r.lfc > 0));
  const down = $derived(rows.filter((r) => sig(r) && r.lfc < 0));
  const up2 = $derived(up.filter((r) => r.lfc >= 1).length);
  const down2 = $derived(down.filter((r) => r.lfc <= -1).length);
  const testedN = $derived(rows.filter((r) => r.padj !== null).length);

  // ---- table ----
  let text = $state('');
  let onlySig = $state(true);
  let sortKey = $state<'padj' | 'lfc' | 'baseMean' | 'label'>('padj');
  let sortDir = $state(1);
  const ROW_H = 26;
  let scroller = $state<HTMLDivElement>();
  let scrollTop = $state(0);
  let viewH = $state(200);

  const filtered = $derived.by(() => {
    const q = text.trim().toLowerCase();
    let list = rows.filter((r) => {
      if (onlySig && res?.tested && !sig(r)) return false;
      if (!res?.tested && onlySig && Math.abs(r.lfc) < 1) return false;
      if (!q) return true;
      return r.label.toLowerCase().includes(q) || r.name.toLowerCase().includes(q) || r.product.toLowerCase().includes(q);
    });
    const k = sortKey;
    const val = (r: Row) =>
      k === 'padj' ? (r.padj ?? (res?.tested ? 2 : -Math.abs(r.lfc))) : k === 'lfc' ? r.lfc : k === 'baseMean' ? r.baseMean : 0;
    list = [...list].sort((a, b) => (k === 'label' ? a.label.localeCompare(b.label, 'en', { numeric: true }) : val(a) - val(b)) * sortDir);
    return list;
  });
  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW_H) - 5));
  const visible = $derived(filtered.slice(first, first + Math.ceil(viewH / ROW_H) + 10));

  function sortBy(k: typeof sortKey) {
    if (sortKey === k) sortDir = -sortDir;
    else {
      sortKey = k;
      sortDir = k === 'padj' || k === 'label' ? 1 : -1;
    }
  }
  const arrow = (k: string) => (sortKey === k ? (sortDir === 1 ? ' ↑' : ' ↓') : '');

  function open(id: number) {
    const c = rna.counts;
    if (!c) return;
    const f = c.features[c.row.get(id) ?? -1];
    if (!f) return;
    focusFeature({ id: f.id, record: f.record, start: f.start, end: f.end, strand: f.strand });
    recordPlace();
  }

  const fp = (p: number | null) => (p === null ? '—' : p < 0.001 ? p.toExponential(1) : dec(p, 3));
  const fm = (v: number) => (v >= 100 ? num(Math.round(v)) : dec(v, 1));

  // ---- plots ----
  let plot = $state<'ma' | 'volcano' | 'heatmap'>('volcano');

  // heatmap: the 40 most significant genes (or the largest changes without a test), z-scored per gene
  const heat = $derived.by(() => {
    const d = res;
    const ln = logNormalized();
    const c = rna.counts;
    if (!d || !ln || !c) return null;
    const keepCols = ln.conds.map((cd, j) => ({ cd, j })).filter((x) => x.cd === d.a || x.cd === d.b);
    keepCols.sort((x, y) => (x.cd === d.a ? 0 : 1) - (y.cd === d.a ? 0 : 1));
    const ranked = rows
      .filter((r) => r.baseMean > 0)
      .sort((x, y) => (d.tested ? (x.padj ?? 2) - (y.padj ?? 2) : Math.abs(y.lfc) - Math.abs(x.lfc)))
      .filter((r) => !d.tested || (r.padj !== null && r.padj < rna.fdr))
      .slice(0, 40);
    const genes = ranked.map((r) => {
      const i = c.row.get(r.id)!;
      const v = keepCols.map((k) => ln.m[k.j][i]);
      const mu = v.reduce((a, b) => a + b, 0) / v.length;
      const sd = Math.sqrt(v.reduce((a, b) => a + (b - mu) ** 2, 0) / Math.max(1, v.length - 1)) || 1;
      return { id: r.id, label: r.label + (r.name !== r.label ? ` ${r.name}` : ''), z: v.map((x) => (x - mu) / sd) };
    });
    return {
      genes,
      cols: keepCols.map((k) => ({ name: ln.names[k.j], cond: k.cd })),
      title: d.tested ? `${genes.length} most significant genes` : `${genes.length} largest fold changes (no test)`,
    };
  });
  function zColor(z: number) {
    const t = Math.max(-2, Math.min(2, z)) / 2;
    return t >= 0 ? `rgb(${255}, ${Math.round(255 - 170 * t)}, ${Math.round(255 - 190 * t)})` : `rgb(${Math.round(255 + 200 * t)}, ${Math.round(255 + 120 * t)}, 255)`;
  }
  let PW = $state(380);
  let PH = $state(250);
  const M = { l: 40, r: 10, t: 10, b: 34 };

  const pts = $derived.by(() => {
    const list = rows.filter((r) => r.baseMean > 0 && isFinite(r.lfc));
    if (!list.length) return null;
    const lfcLim = Math.min(10, Math.max(2, ...list.map((r) => Math.abs(r.lfc)))) * 1.05;
    const xs = list.map((r) => Math.log10(r.baseMean));
    const xMin = Math.floor(Math.min(...xs)), xMax = Math.ceil(Math.max(...xs));
    const ys = list.map((r) => (r.padj && r.padj > 0 ? -Math.log10(r.padj) : r.padj === 0 ? 300 : 0));
    const yMax = Math.max(3, Math.min(60, Math.max(...ys.filter((y) => y < 300)) * 1.08));
    const w = PW - M.l - M.r, h = PH - M.t - M.b;
    return {
      lfcLim,
      xMin,
      xMax,
      yMax,
      list: list.map((r, i) => {
        const cl = Math.max(-lfcLim, Math.min(lfcLim, r.lfc));
        const s = sig(r) ? (r.lfc > 0 ? 'up' : 'down') : 'ns';
        return {
          r,
          s,
          ma: [M.l + ((xs[i] - xMin) / (xMax - xMin || 1)) * w, M.t + h / 2 - (cl / lfcLim) * (h / 2)],
          vo: [M.l + w / 2 + (cl / lfcLim) * (w / 2), M.t + h - (Math.min(ys[i], yMax) / yMax) * h],
        };
      }),
    };
  });
  // draw non-significant first
  const ordered = $derived(pts ? [...pts.list].sort((a, b) => (a.s === 'ns' ? 0 : 1) - (b.s === 'ns' ? 0 : 1)) : []);
  let hover = $state<{ x: number; y: number; r: Row } | null>(null);
  let wrap = $state<HTMLDivElement>();
  /** Export at a fixed figure size (640 × 480), not the size of the panel. */
  async function exportFig(kind: 'svg' | 'png') {
    if (!res) return;
    PW = 640;
    PH = 480;
    hover = null;
    await tick();
    await exportPlot(svgEl, `${slug(app.genome?.name ?? 'genome')}_${plot === 'heatmap' ? 'heatmap' : res.tested ? plot : 'ma'}_${res.b}_vs_${res.a}`, kind);
    PW = wrap?.clientWidth ?? 380;
    PH = wrap?.clientHeight ?? 250;
  }
  function enter(e: MouseEvent, r: Row) {
    const b = wrap!.getBoundingClientRect();
    hover = { x: unzoom(e.clientX - b.left), y: unzoom(e.clientY - b.top), r };
  }

  async function exportCsv() {
    const d = res;
    if (!d) return;
    const head = ['gene_id', 'name', 'product', 'baseMean', `mean_${d.a}`, `mean_${d.b}`, 'log2FoldChange', 'pvalue', 'padj', 'shrunk_log2FoldChange', 'method', 'fdr_target', 'n_reference', 'n_compared', 'reference', 'compared', 'tested'];
    const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    const lines = [head.join(',')];
    for (const r of [...rows].sort((a, b) => (a.padj ?? 2) - (b.padj ?? 2)))
      lines.push([r.label, r.name, r.product, r.baseMean.toFixed(3), r.meanA.toFixed(3), r.meanB.toFixed(3), r.lfc.toFixed(4), r.pvalue ?? '', r.padj ?? '', r.shrunk === null ? '' : r.shrunk.toFixed(4), d.method, rna.fdr, d.nA, d.nB, d.a, d.b, d.tested].map((x) => esc(String(x))).join(','));
    const base = (app.genome?.name ?? 'genome').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
    if (await saveText(`${base}_DE_${d.b}_vs_${d.a}.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${num(rows.length)} genes`);
  }
</script>

<section class="de" aria-label="Differential expression" bind:clientHeight={panelH}>
  {#if !rna.counts}
    <p class="none">
      Add BAM files in the Samples tab and give each one a condition: here GBX will test which genes change between two conditions.
      <HelpButton id="differential-expression" label="What is differential expression?" />
      <StandQuip line="de" />
    </p>
  {:else if conds.length < 2}
    <p class="none">
      All samples have the same condition ({conds[0] ?? '—'}). Set a different condition for some samples in the Samples tab (for example "control" and "heat") to compare them.
      <HelpButton id="samples" label="Samples and conditions" />
    </p>
  {:else}
    <div class="toolbar">
      <label>Compare <select bind:value={rna.deB}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select></label>
      <label>against <select bind:value={rna.deA}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select></label>
      <label title="Target false discovery rate across repeated experiments">
        FDR
        <select bind:value={rna.fdr}>
          {#each [0.01, 0.05, 0.1] as v (v)}<option value={v}>{v * 100}%</option>{/each}
        </select>
      </label>
      <label title="Built-in: fast DESeq2-like method inside GBX. DESeq2: the reference R package, run on your computer if R is installed.">
        Method
        <select bind:value={rna.deMethod} onchange={() => rna.deMethod === 'deseq2' && checkR()}>
          <option value="builtin">GBX built-in</option>
          <option value="deseq2">DESeq2 (R)</option>
        </select>
      </label>
      <span class="n">{nB} vs {nA} samples</span>
      {#if rna.deBusy}<span class="n">computing…</span>{/if}
      <span class="sp"></span>
      <button onclick={exportCsv} disabled={!res}>Export results</button>
      <HelpButton id="differential-expression" label="How does the test work?" />
    </div>

    {#if rna.deMethod === 'deseq2' && rna.rStatus && !rna.rStatus.deseq2}
      <div class="rnote">
        <strong>DESeq2 is not available on this computer.</strong> {rna.rStatus.message}
        <ol>
          <li>Install R from <code>https://cran.r-project.org</code> (free).</li>
          <li>Open R and run: <code>install.packages("BiocManager"); BiocManager::install(c("DESeq2", "apeglm"))</code></li>
          <li>Come back here and choose DESeq2 again. GBX finds R by itself.</li>
        </ol>
        GBX built-in is available for exploratory analysis. <HelpButton id="deseq2" />
      </div>
    {/if}
    {#if rna.deA === rna.deB}
      <p class="none">Choose two different conditions.</p>
    {:else if failedSamples.length}
      <p class="none" role="status">Review these failed samples in the Samples panel before comparing: {failedSamples.map((s) => s.name).join(', ')}.</p>
    {:else if pendingSamples}
      <p class="none" role="status">Waiting for all samples in this comparison to finish scanning…</p>
    {:else if res}
      <div class="summary" class:untested={!res.tested}>
        {#if res.tested}
          <p class="big">
            <strong class="up">{num(up.length)}</strong> genes higher and <strong class="down">{num(down.length)}</strong> genes lower in
            <b>{res.b}</b> than in <b>{res.a}</b>
            {#if compact}<button class="link more" onclick={() => (showMore = !showMore)} aria-expanded={showMore}>{showMore ? 'less' : 'details'}</button>{/if}
          </p>
          {#if !compact || showMore}
          <p class="method">Method: {res.method}{rna.deMethod === 'deseq2' && rna.deBusy ? ' · running DESeq2 in R…' : ''}</p>
          <p>
            Adjusted p-value below {rna.fdr} ({rna.fdr * 100}% FDR target) among {num(testedN)} genes with adjusted p-values. Of these, {num(up2)} up and {num(down2)} down change at least two-fold.
            {#if res.nA === 1 || res.nB === 1}<span class="warn">One condition has a single sample: its variability is not measured and is assumed to be like that of the other condition. Treat the results as exploratory and confirm them with biological replicates. <HelpButton id="replicates" /></span>
            {:else if res.nA < 3 || res.nB < 3}<span class="warn">With fewer than three samples per condition the test has little power: many real changes may be missed. <HelpButton id="replicates" /></span>{/if}
          </p>
          {:else if res.nA < 3 || res.nB < 3}
          <p class="warn">Few replicates: see details.</p>
          {/if}
        {:else}
          <p class="big">Fold changes only: {res.nA === 1 && res.nB === 1 ? 'one sample per condition' : 'limited replication'}</p>
          <p>
            {res.note} Genes with at least a two-fold change are listed as candidates; use independent biological replicates for follow-up.
            <HelpButton id="replicates" label="Why replicates?" />
          </p>
        {/if}
      </div>

      <div class="cols">
        <div class="plotbox">
          <div class="tabs" role="tablist">
            <button role="tab" aria-selected={plot === 'volcano'} class:on={plot === 'volcano'} onclick={() => (plot = 'volcano')} disabled={!res.tested}>Volcano</button>
            <button role="tab" aria-selected={plot === 'ma'} class:on={plot === 'ma' || (!res.tested && plot !== 'heatmap')} onclick={() => (plot = 'ma')}>MA plot</button>
            <button role="tab" aria-selected={plot === 'heatmap'} class:on={plot === 'heatmap'} onclick={() => (plot = 'heatmap')}>Heatmap</button>
            <HelpButton id={plot === 'heatmap' ? 'heatmap' : plot === 'volcano' && res.tested ? 'volcano-plot' : 'ma-plot'} label="How to read it" />
            <span class="tsp"></span>
            <button class="exp" onclick={() => exportFig('svg')} title="Save the plot as an SVG vector image (editable in Inkscape or Illustrator)">SVG</button>
            <button class="exp" onclick={() => exportFig('png')} title="Save the plot as a PNG image">PNG</button>
          </div>
          {#if pts}
            {@const p = pts}
            {@const mode = plot === 'heatmap' ? 'heatmap' : res.tested ? plot : 'ma'}
            {@const w = PW - M.l - M.r}
            {@const h = PH - M.t - M.b}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div class="svgwrap" bind:this={wrap} bind:clientWidth={PW} bind:clientHeight={PH} onmouseleave={() => (hover = null)}>
              <svg bind:this={svgEl} viewBox="0 0 {PW} {PH}" role="img" aria-label={mode === 'ma' ? 'MA plot' : 'Volcano plot'}>
                {#if mode === 'heatmap'}
                  {@const hm = heat}
                  {#if hm && hm.genes.length}
                    {@const LW = Math.min(150, PW * 0.3)}
                    {@const TH = 34}
                    {@const cw = (PW - LW - 12) / hm.cols.length}
                    {@const rh = Math.max(4, (PH - TH - 22) / hm.genes.length)}
                    {#each hm.cols as c, j (j)}
                      <rect x={LW + j * cw} y={TH - 10} width={cw - 1} height="6" fill={conditionColor(c.cond)} />
                      {#if cw > 26}<text class="tick" x={LW + j * cw + cw / 2} y={TH - 14} text-anchor="middle">{c.name}</text>{/if}
                    {/each}
                    {#each hm.genes as gn, i (gn.id)}
                      {#each gn.z as z, j (j)}
                        <rect x={LW + j * cw} y={TH + i * rh} width={cw - 1} height={Math.max(1, rh - 1)} fill={zColor(z)} onclick={() => open(gn.id)} role="button" tabindex="-1" onkeydown={() => {}}><title>{gn.label} · {hm.cols[j].name}: z = {dec(z)}</title></rect>
                      {/each}
                      {#if rh >= 8}<text class="tick" x={LW - 4} y={TH + i * rh + rh / 2 + 3} text-anchor="end">{gn.label}</text>{/if}
                    {/each}
                    <text class="axl" x={LW} y={PH - 6}>{hm.title} · colour = z-score of log2 normalised counts (blue low, red high)</text>
                  {:else}
                    <text class="axl" x={PW / 2} y={PH / 2} text-anchor="middle">No gene to show</text>
                  {/if}
                {:else if mode === 'ma'}
                  <line class="zero" x1={M.l} x2={M.l + w} y1={M.t + h / 2} y2={M.t + h / 2} />
                  {#each [1, -1] as s (s)}
                    <line class="thr" x1={M.l} x2={M.l + w} y1={M.t + h / 2 - (s / p.lfcLim) * (h / 2)} y2={M.t + h / 2 - (s / p.lfcLim) * (h / 2)} />
                  {/each}
                  {#each Array.from({ length: p.xMax - p.xMin + 1 }, (_, i) => p.xMin + i) as e (e)}
                    <text class="tick" x={M.l + ((e - p.xMin) / (p.xMax - p.xMin || 1)) * w} y={PH - 18} text-anchor="middle">{num(Math.pow(10, e))}</text>
                  {/each}
                  {#each [-Math.floor(p.lfcLim), 0, Math.floor(p.lfcLim)] as t (t)}
                    <text class="tick" x={M.l - 5} y={M.t + h / 2 - (t / p.lfcLim) * (h / 2) + 3} text-anchor="end">{t}</text>
                  {/each}
                  <text class="axl" x={M.l + w / 2} y={PH - 3} text-anchor="middle">mean expression (normalised counts, log scale)</text>
                  <text class="axl" transform="translate(11 {M.t + h / 2}) rotate(-90)" text-anchor="middle">log2 fold change</text>
                {:else}
                  <line class="thr" x1={M.l} x2={M.l + w} y1={M.t + h - (-Math.log10(rna.fdr) / p.yMax) * h} y2={M.t + h - (-Math.log10(rna.fdr) / p.yMax) * h} />
                  {#each [1, -1] as s (s)}
                    <line class="thr" x1={M.l + w / 2 + (s / p.lfcLim) * (w / 2)} x2={M.l + w / 2 + (s / p.lfcLim) * (w / 2)} y1={M.t} y2={M.t + h} />
                  {/each}
                  <line class="zero" x1={M.l} x2={M.l + w} y1={M.t + h} y2={M.t + h} />
                  {#each [-Math.floor(p.lfcLim), 0, Math.floor(p.lfcLim)] as t (t)}
                    <text class="tick" x={M.l + w / 2 + (t / p.lfcLim) * (w / 2)} y={PH - 18} text-anchor="middle">{t}</text>
                  {/each}
                  {#each [0, Math.round(p.yMax / 2), Math.floor(p.yMax)] as t (t)}
                    <text class="tick" x={M.l - 5} y={M.t + h - (t / p.yMax) * h + 3} text-anchor="end">{t}</text>
                  {/each}
                  <text class="axl" x={M.l + w / 2} y={PH - 3} text-anchor="middle">log2 fold change ({res.b} vs {res.a})</text>
                  <text class="axl" transform="translate(11 {M.t + h / 2}) rotate(-90)" text-anchor="middle">−log10 adjusted p-value</text>
                {/if}
                {#each mode === 'heatmap' ? [] : ordered as d (d.r.id)}
                  {@const xy = mode === 'ma' ? d.ma : d.vo}
                  <!-- svelte-ignore a11y_click_events_have_key_events -->
                  <circle
                    cx={xy[0]}
                    cy={xy[1]}
                    r={d.s === 'ns' ? 2 : 2.8}
                    class={d.s}
                    class:sel={d.r.id === app.selected}
                    onmouseenter={(e) => enter(e, d.r)}
                    onclick={() => open(d.r.id)}
                    role="button"
                    tabindex="-1"
                  />
                {/each}
              </svg>
              {#if hover}
                <div class="tip" class:flip={hover.x > (wrap?.clientWidth ?? 400) * 0.55} style:left="{hover.x}px" style:top="{hover.y}px">
                  <strong>{hover.r.label}</strong>{hover.r.name !== hover.r.label ? ` · ${hover.r.name}` : ''}<br />
                  {#if hover.r.product}<span class="dim">{hover.r.product}</span><br />{/if}
                  log2FC {dec(hover.r.lfc)} ({foldWords(hover.r.lfc, res.b)})<br />
                  padj {fp(hover.r.padj)} · mean {fm(hover.r.baseMean)}
                </div>
              {/if}
            </div>
            <p class="legend">
              <span><i class="up"></i>higher in {res.b}</span>
              <span><i class="down"></i>lower in {res.b}</span>
              <span><i class="ns"></i>not significant</span>
              <span>dashed lines: {mode === 'ma' ? 'two-fold change' : `padj ${rna.fdr} and two-fold change`} · click a dot to open the gene</span>
            </p>
          {/if}
        </div>

        <div class="list">
          <div class="ltool">
            <input type="search" placeholder="Filter genes" bind:value={text} aria-label="Filter genes" />
            <label class="check"><input type="checkbox" bind:checked={onlySig} /> {res.tested ? 'Only significant' : 'Only ≥ 2-fold'}</label>
            <span class="n">{num(filtered.length)}</span>
          </div>
          <div class="head">
            <button onclick={() => sortBy('label')}>Gene{arrow('label')}</button>
            <button class="r" onclick={() => sortBy('baseMean')} title="Average normalised count across all samples">Mean{arrow('baseMean')}</button>
            <button class="r" onclick={() => sortBy('lfc')} title="log2 fold change: 1 = twice as high in {res.b}">log2FC{arrow('lfc')}</button>
            <button class="r" onclick={() => sortBy('padj')} title="Adjusted p-value (Benjamini–Hochberg)">padj{arrow('padj')}</button>
          </div>
          <div class="body" bind:this={scroller} bind:clientHeight={viewH} onscroll={() => (scrollTop = scroller?.scrollTop ?? 0)}>
            <div style:height="{filtered.length * ROW_H}px" style:position="relative">
              {#each visible as r, k (r.id)}
                <div class="row" class:sel={r.id === app.selected} style:top="{(first + k) * ROW_H}px" onclick={() => open(r.id)} onkeydown={() => {}} role="row" tabindex="-1" title={r.product}>
                  <span class="ell"><b>{r.label}</b>{r.name !== r.label ? ` ${r.name}` : ''} <span class="dim">{r.product}</span></span>
                  <span class="r num">{fm(r.baseMean)}</span>
                  <span class="r num" class:up={r.lfc >= 1} class:down={r.lfc <= -1}>{dec(r.lfc)}</span>
                  <span class="r num">{fp(r.padj)}</span>
                </div>
              {/each}
            </div>
            {#if !filtered.length}<p class="none small">No gene matches.</p>{/if}
          </div>
          {#if !compact || showMore}
          <p class="sf">
            Size factors (depth correction):
            {#each res.sizeFactors as s (s.sampleId)}<span><i style:background={conditionColor(s.condition)}></i>{s.name} {dec(s.factor)}</span>{/each}
          </p>
          {/if}
        </div>
      </div>
    {:else if error}
      <p class="none" role="status">Comparison failed: {error} <button onclick={async () => { if (rna.deMethod === 'deseq2') void checkR(true); await runDe(true); }}>Retry comparison</button></p>
    {:else if !rna.deBusy}
      <p class="none">Waiting for the counts…</p>
    {/if}
  {/if}
</section>

<style>
  .de {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    overflow: hidden;
  }
  .toolbar,
  .ltool {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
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
  .n {
    color: var(--ink-muted);
    font-size: 12px;
  }
  .summary {
    padding: 8px 14px;
    border-bottom: 1px solid var(--line);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .summary p {
    margin: 0 0 3px;
    max-width: 110ch;
  }
  .method {
    color: var(--ink-muted);
    font-size: 12px;
  }
  .rnote {
    margin: 8px 12px;
    padding: 10px 12px;
    border: 1px solid var(--warn, #b26b00);
    border-radius: 8px;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .rnote ol {
    margin: 4px 0;
    padding-left: 20px;
  }
  .rnote code {
    font-family: var(--mono);
    font-size: 11.5px;
    background: var(--panel);
    padding: 1px 4px;
    border-radius: 4px;
  }
  .summary .big {
    font-size: 15px;
  }
  .summary.untested .big {
    color: var(--ink);
  }
  .warn {
    color: var(--warn, #b26b00);
  }
  strong.up,
  .num.up {
    color: #c0392b;
  }
  strong.down,
  .num.down {
    color: #2563a8;
  }
  .cols {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(300px, max(420px, 38%)) minmax(0, 1fr);
  }
  .plotbox {
    border-right: 1px solid var(--line);
    padding: 6px 10px;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .tabs {
    display: flex;
    gap: 4px;
    align-items: center;
    margin-bottom: 4px;
  }
  .tabs button {
    height: 24px;
    padding: 0 10px;
    font-size: 12px;
  }
  .tsp {
    flex: 1;
  }
  .tabs button.exp {
    padding: 0 7px;
    font-size: 11.5px;
  }
  .tabs button.on {
    background: var(--selected-bg);
    font-weight: 700;
  }
  .svgwrap {
    position: relative;
    flex: 1;
    min-height: 120px;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    display: block;
  }
  circle {
    cursor: pointer;
  }
  circle.ns {
    fill: var(--ink-muted);
    opacity: 0.35;
  }
  circle.up {
    fill: #d64b3a;
    opacity: 0.85;
  }
  circle.down {
    fill: #2f73c0;
    opacity: 0.85;
  }
  circle.sel {
    stroke: var(--ink);
    stroke-width: 2;
    r: 5;
  }
  .zero {
    stroke: var(--line-strong, var(--ink-muted));
    stroke-width: 1;
  }
  .thr {
    stroke: var(--ink-muted);
    stroke-dasharray: 3 3;
    opacity: 0.6;
  }
  .tick {
    font-size: 9.5px;
    fill: var(--ink-muted);
  }
  .axl {
    font-size: 11.5px;
    fill: var(--ink-muted);
  }
  .tip {
    position: absolute;
    transform: translate(12px, -50%);
    pointer-events: none;
    background: var(--tip-bg);
    color: var(--tip-ink);
    padding: 6px 9px;
    border-radius: 6px;
    font-size: 12px;
    line-height: 1.35;
    max-width: 240px;
    z-index: 3;
  }
  .tip.flip {
    transform: translate(calc(-100% - 12px), -50%);
  }
  .legend {
    display: flex;
    flex-wrap: wrap;
    gap: 4px 12px;
    font-size: 11.5px;
    color: var(--ink-muted);
    margin: 4px 0 0;
  }
  .legend i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 4px;
    margin-right: 4px;
  }
  i.up {
    background: #d64b3a;
  }
  i.down {
    background: #2f73c0;
  }
  i.ns {
    background: var(--ink-muted);
    opacity: 0.5;
  }
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .ltool input[type='search'] {
    width: 180px;
  }
  .check {
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 72px 64px 70px;
    column-gap: 8px;
    align-items: center;
    padding: 0 12px;
  }
  .head {
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  .head button {
    height: 26px;
    border: none;
    background: none;
    padding: 0;
    font-size: 12px;
    font-weight: 700;
    text-align: left;
    color: var(--ink-muted);
  }
  .head button.r {
    text-align: right;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    position: relative;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 26px;
    font-size: 12.5px;
    cursor: pointer;
    border-bottom: 1px solid var(--line-soft, transparent);
  }
  .row:hover {
    background: var(--hover-bg, var(--panel));
  }
  .row.sel {
    background: var(--selected-bg);
  }
  .r {
    text-align: right;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .dim {
    color: var(--ink-muted);
  }
  .sf {
    margin: 0;
    padding: 5px 12px;
    border-top: 1px solid var(--line);
    font-size: 11.5px;
    color: var(--ink-muted);
    display: flex;
    flex-wrap: wrap;
    gap: 4px 10px;
  }
  .sf i {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    margin-right: 4px;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
    font-size: 13px;
    line-height: 1.5;
    max-width: 80ch;
  }
  .none.small {
    padding: 10px;
  }
  .more {
    margin-left: 10px;
    font-size: 13px;
    font-weight: 400;
  }
</style>
