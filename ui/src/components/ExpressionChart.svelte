<script lang="ts">
  // Expression of one gene across samples, grouped by condition.
  import { rna, currentDe, conditionColor, conditions, normalizedAll, UNIT_LABEL } from '../lib/samples.svelte';
  import { num, foldWords, dec } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import { exportPlot } from '../lib/figure';
  import { app } from '../lib/store.svelte';
  let svgEl = $state<SVGSVGElement>();

  let { featureId }: { featureId: number } = $props();

  const data = $derived.by(() => {
    const c = rna.counts;
    if (!c) return null;
    const i = c.row.get(featureId);
    if (i === undefined) return null;
    const lengths = c.features.map((f) => f.length);
    const unit = rna.unit;
    const all = normalizedAll(c.counts, lengths, unit);
    const bars = c.samples.map((s, j) => {
      const smp = rna.samples.find((x) => x.id === s.id);
      return { name: smp?.name ?? s.name, condition: smp?.condition ?? '', value: all[j][i], raw: c.counts[j][i] };
    });
    const conds = conditions().filter((cd) => bars.some((b) => b.condition === cd));
    const groups = conds.map((cd) => {
      const vs = bars.filter((b) => b.condition === cd);
      return { cond: cd, bars: vs, mean: vs.reduce((a, b) => a + b.value, 0) / Math.max(1, vs.length) };
    });
    return { groups, unit, max: Math.max(1e-9, ...bars.map((b) => b.value)) };
  });

  // per-sample values in every unit, for the table
  const table = $derived.by(() => {
    const c = rna.counts;
    if (!c) return null;
    const i = c.row.get(featureId);
    if (i === undefined) return null;
    const lengths = c.features.map((f) => f.length);
    const [cpm, tpm, rpkm] = (['cpm', 'tpm', 'rpkm'] as const).map((u) => normalizedAll(c.counts, lengths, u));
    const rows = c.samples.map((s, j) => {
      const smp = rna.samples.find((x) => x.id === s.id);
      const anti = c.antisense?.[j]?.[i];
      return {
        name: smp?.name ?? s.name,
        condition: smp?.condition ?? '',
        raw: c.counts[j][i],
        cpm: cpm[j][i],
        tpm: tpm[j][i],
        rpkm: rpkm[j][i],
        anti: anti === undefined || anti === null ? null : anti,
      };
    });
    return { rows, length: c.features[i].length, paired: rna.samples.some((s) => s.result?.paired) };
  });
  let showTable = $state(true);

  const W = 300;
  const H = 120;
  const fmt = (v: number) => (v >= 100 ? Math.round(v).toLocaleString('en-US') : v.toLocaleString('en-US', { maximumFractionDigits: v >= 10 ? 1 : 2 }));

  const layout = $derived.by(() => {
    if (!data) return [];
    const n = data.groups.reduce((a, g) => a + g.bars.length, 0);
    const gap = 10;
    const bw = Math.max(6, Math.min(26, (W - gap * (data.groups.length - 1)) / Math.max(1, n) - 3));
    let x = 0;
    return data.groups.map((g) => {
      const x0 = x;
      const bars = g.bars.map((b) => {
        const bx = x;
        x += bw + 3;
        return { ...b, x: bx, h: (b.value / data.max) * (H - 24) };
      });
      const x1 = x - 3;
      x += gap;
      return { ...g, x0, x1, bars, bw, meanY: H - 14 - (g.mean / data.max) * (H - 24) };
    });
  });

  // prefer the comparison chosen in the Differential expression tab
  const lfc = $derived.by(() => {
    if (!data || data.groups.length < 2) return null;
    const a = data.groups.find((g) => g.cond === rna.deA) ?? data.groups[0];
    const b = data.groups.find((g) => g.cond === rna.deB && g !== a) ?? data.groups.find((g) => g !== a)!;
    return { a: a.cond, b: b.cond, v: Math.log2((b.mean + 1) / (a.mean + 1)) };
  });
  const de = $derived.by(() => {
    const d = currentDe();
    if (!d) return null;
    const i = d.row.get(featureId);
    return i === undefined ? null : { d, g: d.genes[i] };
  });
</script>

{#if data}
  <section class="expr">
    <h3>RNA-seq <span class="unit">{UNIT_LABEL[data.unit]}</span> <HelpButton id="normalization" /><span class="sp"></span><button class="exp" onclick={() => exportPlot(svgEl, `${app.detail?.qualifiers.find(([k]) => k === 'locus_tag')?.[1] ?? 'gene'}_expression`, 'svg')} title="Save the chart as SVG">SVG</button></h3>
    <svg bind:this={svgEl} viewBox="0 0 {W} {H}" role="img" aria-label="Expression of the gene in each sample">
      <line x1="0" x2={W} y1={H - 14} y2={H - 14} class="axis" />
      {#each layout as g (g.cond)}
        {#each g.bars as b, k (k)}
          <rect x={b.x} y={H - 14 - b.h} width={g.bw} height={Math.max(0.5, b.h)} rx="2" fill={conditionColor(g.cond)} opacity="0.85">
            <title>{b.name}: {fmt(b.value)} ({num(b.raw)} reads)</title>
          </rect>
        {/each}
        <line x1={g.x0 - 2} x2={g.x1 + 2} y1={g.meanY} y2={g.meanY} class="mean" />
        <text x={(g.x0 + g.x1) / 2} y={H - 2} text-anchor="middle" class="lbl">{g.cond}</text>
        <text x={(g.x0 + g.x1) / 2} y={Math.max(9, g.meanY - 4)} text-anchor="middle" class="val">{fmt(g.mean)}</text>
      {/each}
    </svg>
    <p class="note">Bars are samples, the line is the mean of each condition. Change the unit in the Gene expression tab.</p>
    {#if de && de.g.padj !== null}
      {@const g = de.g}
      {@const padj = de.g.padj}
      <p class="lfc">
        <strong>{padj < rna.fdr ? 'Differentially expressed' : 'Not significant'}</strong>
        in {de.d.b} vs {de.d.a}: log2FC {dec(g.log2fc)} ({foldWords(g.log2fc, de.d.b)}), padj {padj < 0.001 ? padj.toExponential(1) : dec(padj, 3)}.
        <HelpButton id="differential-expression" />
      </p>
    {:else if lfc}
      <p class="lfc">
        {lfc.b} vs {lfc.a}: log2FC <strong>{dec(lfc.v)}</strong>, {foldWords(lfc.v, lfc.b)}.
        <span>Exploratory: computed on the mean {UNIT_LABEL[data.unit]}, no statistical test. Run the test in the Differential expression tab.</span>
        <HelpButton id="log2fc" />
      </p>
    {/if}
    {#if de && de.g}
      {@const g = de.g}
      <dl class="stats">
        <dt title="Average normalised count over all samples">Base mean</dt><dd>{dec(g.baseMean, 1)}</dd>
        <dt>Mean {de.d.a}</dt><dd>{dec(g.meanA, 1)}</dd>
        <dt>Mean {de.d.b}</dt><dd>{dec(g.meanB, 1)}</dd>
        <dt title="log2 fold change and its standard error">log2FC ± SE</dt><dd>{dec(g.log2fc)}{g.lfcSe !== null ? ` ± ${dec(g.lfcSe)}` : ''}</dd>
        <dt>p-value</dt><dd>{g.pvalue === null ? '—' : g.pvalue < 0.001 ? g.pvalue.toExponential(1) : dec(g.pvalue, 3)}</dd>
        <dt title="Adjusted for testing many genes (Benjamini–Hochberg)">padj</dt><dd>{g.padj === null ? 'not tested (low counts)' : g.padj < 0.001 ? g.padj.toExponential(1) : dec(g.padj, 3)}</dd>
        <dt title="Biological variability between replicates">Dispersion</dt><dd>{g.dispersion === null ? '—' : dec(g.dispersion, 3)}</dd>
      </dl>
    {/if}
    {#if table}
      <button class="disclose" onclick={() => (showTable = !showTable)} aria-expanded={showTable}>
        {showTable ? '▾' : '▸'} Values per sample (counts, CPM, TPM, {table.paired ? 'FPKM' : 'RPKM'}) <HelpButton id="normalization" />
      </button>
      {#if showTable}
        <div class="tw">
          <table>
            <thead>
              <tr><th class="l">Sample</th><th title="Reads assigned to the gene">Reads</th><th>CPM</th><th>TPM</th><th>{table.paired ? 'FPKM' : 'RPKM'}</th>{#if table.rows.some((r) => r.anti !== null)}<th title="Reads on the opposite strand, as % of the gene's reads">Antis.</th>{/if}</tr>
            </thead>
            <tbody>
              {#each table.rows as r (r.name)}
                <tr>
                  <td class="l"><i style:background={conditionColor(r.condition)}></i>{r.name}</td>
                  <td>{num(r.raw)}</td>
                  <td>{fmt(r.cpm)}</td>
                  <td>{fmt(r.tpm)}</td>
                  <td>{fmt(r.rpkm)}</td>
                  {#if table.rows.some((x) => x.anti !== null)}<td>{r.anti === null ? '' : `${dec((r.anti / Math.max(1, r.raw)) * 100, 1)}%`}</td>{/if}
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <p class="note">Gene length used for TPM and {table.paired ? 'FPKM' : 'RPKM'}: {num(table.length)} bp.</p>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .expr {
    margin-top: 16px;
  }
  .sp {
    flex: 1;
  }
  button.exp {
    height: 20px;
    padding: 0 6px;
    font-size: 11.5px;
    font-weight: 600;
  }
  .stats {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 2px 12px;
    font-size: 12.5px;
    margin: 8px 0 4px;
  }
  .stats dt {
    color: var(--ink-muted);
    cursor: help;
  }
  .stats dd {
    margin: 0;
    font-variant-numeric: tabular-nums;
  }
  .disclose {
    border: none;
    background: none;
    padding: 0;
    height: auto;
    font-weight: 700;
    font-size: 12.5px;
    margin-top: 8px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tw {
    overflow-x: auto;
    margin-top: 4px;
  }
  table {
    border-collapse: collapse;
    font-size: 12px;
    width: 100%;
  }
  th {
    color: var(--ink-muted);
    font-weight: 700;
    text-align: right;
    padding: 3px 5px;
    border-bottom: 1px solid var(--line);
  }
  td {
    text-align: right;
    padding: 3px 5px;
    border-bottom: 1px solid var(--line);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .l {
    text-align: left;
  }
  td i {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    margin-right: 5px;
  }
  .note {
    margin: 2px 0 0;
    font-size: 11.5px;
    color: var(--ink-muted);
  }
  h3 {
    font-size: 13px;
    margin: 0 0 8px;
    display: flex;
    gap: 8px;
    align-items: baseline;
  }
  .unit {
    font-weight: 400;
    font-size: 12px;
    color: var(--ink-muted);
  }
  svg {
    width: 100%;
    height: auto;
    overflow: visible;
  }
  .axis {
    stroke: var(--line);
  }
  .mean {
    stroke: var(--ink);
    stroke-width: 1.5;
  }
  .lbl {
    font-size: 11.5px;
    fill: var(--ink-muted);
  }
  .val {
    font-size: 11.5px;
    fill: var(--ink);
    font-weight: 700;
  }
  .lfc {
    margin: 6px 0 0;
    font-size: 12.5px;
  }
  .lfc span {
    color: var(--ink-muted);
    font-size: 12px;
  }
</style>
