<script lang="ts">
  // Sample quality: per-sample metrics with traffic lights, PCA and correlation.
  import { num, dec } from '../lib/format';
  import { rna, conditionColor, libIndex, libraryOf, pca, correlations, type Sample } from '../lib/samples.svelte';
  import PanelEmpty from './PanelEmpty.svelte';
  import ReferenceAudit from './ReferenceAudit.svelte';
  import HelpButton from './HelpButton.svelte';
  import { exportPlot } from '../lib/figure';
  let { onSamples }: { onSamples: () => void } = $props();
  let pcaEl = $state<SVGSVGElement>();
  let heatEl = $state<SVGSVGElement>();

  type Level = 'good' | 'warn' | 'bad' | '';
  interface Metric {
    v: string;
    lvl: Level;
    why: string;
  }

  const done = $derived(rna.samples.filter((s) => s.status === 'done' && s.result));

  function pctv(a: number, b: number) {
    return b ? (a / b) * 100 : 0;
  }
  const fmtp = (v: number) => `${dec(v, 1)}%`;

  function metrics(s: Sample) {
    const r = s.result!;
    const lib = libraryOf(s);
    const st = r.stats[libIndex(lib)];
    const frag = r.fragments;
    const assigned = pctv(st.assigned, frag);
    const amb = pctv(st.ambiguous, frag);
    const nof = pctv(st.noFeature, frag);
    const rrna = pctv(r.byKind.find(([k]) => k === 'rRNA')?.[1] ?? 0, st.assigned);
    const mapped = r.recordsRead - r.unmapped - r.secondaryOrSupplementary;
    const multi = pctv(r.multimapping, Math.max(1, mapped));
    const sense = r.senseFraction * 100;
    // depth judged per gene, so it fits small and large genomes alike
    const nGenes = Math.max(1, rna.counts?.features.length ?? 1);
    const perGene = st.assigned / nGenes;
    const depth: Metric = {
      v: num(frag),
      lvl: perGene >= 300 ? 'good' : perGene >= 50 ? 'warn' : 'bad',
      why: `${num(Math.round(perGene))} assigned reads per gene on average (${num(nGenes)} genes). ${
        perGene >= 300 ? 'Plenty for counting.' : perGene >= 50 ? 'Usable, but weakly expressed genes will have few reads.' : 'Few reads: counts will be noisy.'
      }`,
    };
    const asg: Metric = {
      v: fmtp(assigned),
      lvl: assigned >= 70 ? 'good' : assigned >= 40 ? 'warn' : 'bad',
      why:
        assigned >= 70
          ? 'Most reads fall on annotated genes.'
          : 'Many reads are not counted: check the library type, that the BAM matches this genome, or look for intergenic or DNA contamination.',
    };
    const ambm: Metric = { v: fmtp(amb), lvl: amb <= 10 ? 'good' : 'warn', why: amb <= 10 ? 'Normal share of reads on overlapping genes.' : 'Many reads fall on two overlapping genes and are not counted.' };
    const nofm: Metric = { v: fmtp(nof), lvl: nof <= 25 ? 'good' : nof <= 50 ? 'warn' : 'bad', why: 'Reads outside annotated genes: intergenic RNA, unannotated genes or genomic DNA.' };
    const rr: Metric = {
      v: fmtp(rrna),
      lvl: rrna <= 20 ? 'good' : rrna <= 60 ? 'warn' : 'bad',
      why: rrna <= 20 ? 'rRNA was removed well (or is low).' : rrna <= 60 ? 'Partial rRNA depletion: fewer reads left for mRNA.' : 'Mostly rRNA: depletion was not done or did not work; mRNA counts are low.',
    };
    const mm: Metric = { v: fmtp(multi), lvl: multi <= 15 ? 'good' : 'warn', why: 'Reads that fit several places (rRNA operons, IS elements); they are not counted.' };
    const strand: Metric =
      lib === 'unstranded'
        ? { v: `${dec(sense, 0)}% sense`, lvl: r.inferredLibrary === 'unstranded' ? 'good' : 'warn', why: r.inferredLibrary === 'unstranded' ? 'Reads come from both strands equally: unstranded library.' : `Detected as ${r.inferredLibrary} stranded but counted as unstranded.` }
        : {
            v: `${dec(lib === 'reverse' ? 100 - sense : sense, 0)}% on gene strand`,
            lvl: (lib === 'reverse' ? 100 - sense : sense) >= 90 ? 'good' : (lib === 'reverse' ? 100 - sense : sense) >= 75 ? 'warn' : 'bad',
            why: 'Share of reads in the expected orientation; above 90% means a clean stranded library.',
          };
    return { depth, asg, ambm, nofm, rr, mm, strand, paired: r.paired };
  }

  const cols: { key: 'depth' | 'asg' | 'ambm' | 'nofm' | 'rr' | 'mm' | 'strand'; label: string; tip: string }[] = [
    { key: 'depth', label: 'Reads', tip: 'Reads (or read pairs) that passed the filters; judged by reads per gene' },
    { key: 'asg', label: 'Assigned', tip: 'Share counted on exactly one gene' },
    { key: 'ambm', label: 'Ambiguous', tip: 'Share on two overlapping genes (not counted)' },
    { key: 'nofm', label: 'No gene', tip: 'Share outside annotated genes' },
    { key: 'rr', label: 'rRNA', tip: 'Share of assigned reads on rRNA genes' },
    { key: 'mm', label: 'Multi-mapping', tip: 'Share of mapped reads placed in several locations' },
    { key: 'strand', label: 'Strandedness', tip: 'Orientation of reads relative to genes' },
  ];

  const rowsQ = $derived(done.map((s) => ({ s, m: metrics(s) })));

  // overall verdict in words
  const verdict = $derived.by(() => {
    if (!rowsQ.length) return '';
    const bad = rowsQ.filter((r) => Object.values(r.m).some((x) => typeof x === 'object' && x.lvl === 'bad'));
    const warn = rowsQ.filter((r) => Object.values(r.m).some((x) => typeof x === 'object' && x.lvl === 'warn'));
    if (bad.length) return `${bad.map((r) => r.s.name).join(', ')}: at least one value is in the red range. Open the guide to see what it means.`;
    if (warn.length) return `All samples are usable; ${warn.map((r) => r.s.name).join(', ')} ${warn.length === 1 ? 'has' : 'have'} values worth a look (amber).`;
    return 'All samples look healthy.';
  });

  const pc = $derived.by(() => {
    void rna.counts;
    return rna.counts ? pca() : null;
  });
  const cor = $derived.by(() => {
    void rna.counts;
    return rna.counts ? correlations() : null;
  });

  // PCA interpretation: do replicates cluster?
  const pcaText = $derived.by(() => {
    const p = pc;
    if (!p) return '';
    const conds = [...new Set(p.conds)];
    if (conds.length < 2) return 'All samples have the same condition: the plot shows how similar the replicates are.';
    // for each sample: nearest neighbour has the same condition?
    let ok = 0;
    const odd: string[] = [];
    for (let i = 0; i < p.names.length; i++) {
      let best = -1, bd = Infinity;
      for (let j = 0; j < p.names.length; j++) {
        if (i === j) continue;
        const d = (p.pc1[i] - p.pc1[j]) ** 2 + (p.pc2[i] - p.pc2[j]) ** 2;
        if (d < bd) {
          bd = d;
          best = j;
        }
      }
      if (p.conds[best] === p.conds[i]) ok++;
      else if (p.conds.filter((c) => c === p.conds[i]).length > 1) odd.push(p.names[i]);
    }
    if (ok === p.names.length) return `Replicates cluster together and conditions are separated (PC1 explains ${dec(p.var1 * 100, 0)}% of the variation): a good sign.`;
    if (odd.length) return `${odd.join(', ')} ${odd.length === 1 ? 'is' : 'are'} closer to another condition than to ${odd.length === 1 ? 'its' : 'their'} own replicates: check for an outlier, a sample swap or a batch effect.`;
    return 'Conditions are not clearly separated: the effect of the condition may be small compared with the variation between samples.';
  });

  const corText = $derived.by(() => {
    const c = cor;
    if (!c || c.names.length < 2) return '';
    let minRep = 1, who = '';
    for (let a = 0; a < c.names.length; a++)
      for (let b = a + 1; b < c.names.length; b++)
        if (c.conds[a] === c.conds[b] && !Number.isNaN(c.r[a][b]) && c.r[a][b] < minRep) {
          minRep = c.r[a][b];
          who = `${c.names[a]} and ${c.names[b]}`;
        }
    if (!who) return 'No replicates to compare: correlations between conditions are shown.';
    return minRep >= 0.95
      ? `Replicates agree well (lowest correlation between replicates: ${dec(minRep, 3)}).`
      : `The lowest agreement between replicates is ${dec(minRep, 3)} (${who}): lower than usual (0.95), worth a check.`;
  });

  const PW = 300, PH = 230, PM = 34;
  const pcaPts = $derived.by(() => {
    const p = pc;
    if (!p) return [];
    const ext = (v: number[]) => {
      const lo = Math.min(...v), hi = Math.max(...v);
      const pad = (hi - lo || 1) * 0.15;
      return [lo - pad, hi + pad];
    };
    const [x0, x1] = ext(p.pc1), [y0, y1] = ext(p.pc2);
    return p.names.map((n, i) => ({
      n,
      c: p.conds[i],
      x: PM + ((p.pc1[i] - x0) / (x1 - x0)) * (PW - PM - 8),
      y: 8 + (1 - (p.pc2[i] - y0) / (y1 - y0)) * (PH - PM - 8),
    }));
  });

  const corLo = $derived(cor ? Math.min(0.9, ...cor.r.flat().filter((x) => !Number.isNaN(x))) : 0.9);
</script>

<section class="qc" aria-label="Sample quality">
  <div class="scroll">
    {#if !rna.samples.length}
      <PanelEmpty panel="qc" title="Add RNA-seq samples"
        description="Load your BAM files in the Samples tab (left). After scanning, this page checks every library (reads assigned to genes, rRNA share, strandedness, antisense signal) with a green, amber or red mark, and shows how similar the replicates are (correlation heatmap and PCA), so you can spot a bad sample before comparing conditions.">
        {#snippet actions()}
          <button class="primary" onclick={onSamples}>Open Samples</button>
          <HelpButton id="qc" label="What is checked?" />
        {/snippet}
      </PanelEmpty>
    {:else}
      <div class="full"><ReferenceAudit /></div>
      {#if !done.length}
        <p class="none" role="status">{rna.samples.some((s) => s.status === 'running') ? 'Waiting for the BAM scans to complete…' : 'The scans failed. Open Samples to review errors.'}
          <button onclick={onSamples}>Open Samples</button>
        </p>
      {:else}
      <div class="block">
        <h3>Library metrics <HelpButton id="qc" label="What the numbers mean" /></h3>
        <p class="verdict">{verdict}</p>
        <table>
          <thead>
            <tr>
              <th>Sample</th>
              {#each cols as c (c.key)}<th title={c.tip}>{c.label}</th>{/each}
            </tr>
          </thead>
          <tbody>
            {#each rowsQ as { s, m } (s.id)}
              <tr>
                <td><i style:background={conditionColor(s.condition)}></i>{s.name} <span class="dim">{s.condition}</span></td>
                {#each cols as c (c.key)}
                  {@const x = m[c.key]}
                  <td class="v {x.lvl}" title={x.why}>{x.v}{c.key === 'depth' ? (m.paired ? ' pairs' : '') : ''}</td>
                {/each}
              </tr>
            {/each}
          </tbody>
        </table>
        <p class="hint">Green: fine · amber: worth a look · red: likely problem. Hover a value for an explanation. What matters most is that samples you compare are similar to each other.</p>
      </div>

      <div class="block two">
        <div>
          <h3>PCA <HelpButton id="pca" label="How to read it" /><span class="sp"></span><button class="exp" onclick={() => exportPlot(pcaEl, 'GBX_PCA', 'svg')} disabled={!pc}>SVG</button><button class="exp" onclick={() => exportPlot(pcaEl, 'GBX_PCA', 'png')} disabled={!pc}>PNG</button></h3>
          {#if pc}
            <svg bind:this={pcaEl} viewBox="0 0 {PW} {PH}" role="img" aria-label="PCA of the samples">
              <line class="ax" x1={PM} x2={PW - 8} y1={PH - PM} y2={PH - PM} />
              <line class="ax" x1={PM} x2={PM} y1={8} y2={PH - PM} />
              <text class="axl" x={(PW + PM) / 2} y={PH - 12} text-anchor="middle">PC1 ({dec(pc.var1 * 100, 0)}% of variation)</text>
              <text class="axl" transform="translate(14 {(PH - PM) / 2}) rotate(-90)" text-anchor="middle">PC2 ({dec(pc.var2 * 100, 0)}%)</text>
              {#each pcaPts as p (p.n)}
                <circle cx={p.x} cy={p.y} r="6" fill={conditionColor(p.c)}><title>{p.n} ({p.c})</title></circle>
                <text class="pl" x={p.x > PW * 0.62 ? p.x - 8 : p.x + 8} y={p.y + 3.5} text-anchor={p.x > PW * 0.62 ? 'end' : 'start'}>{p.n}</text>
              {/each}
            </svg>
            <p class="interp">{pcaText}</p>
            <p class="hint">On the {num(pc.genes)} most variable genes, log2 of normalised counts.</p>
          {:else}
            <p class="hint">PCA needs at least three samples.</p>
          {/if}
        </div>
        <div>
          <h3>Correlation between samples <HelpButton id="pca" /><span class="sp"></span><button class="exp" onclick={() => exportPlot(heatEl, 'GBX_sample_correlation', 'svg')} disabled={!cor}>SVG</button><button class="exp" onclick={() => exportPlot(heatEl, 'GBX_sample_correlation', 'png')} disabled={!cor}>PNG</button></h3>
          {#if cor && cor.names.length >= 2}
            {@const n = cor.names.length}
            {@const C = Math.max(30, Math.min(52, Math.floor(420 / n)))}
            {@const LW = 96}
            {@const TH = 80}
            <svg class="heat" bind:this={heatEl} viewBox="0 0 {LW + n * C + 8} {TH + n * C + 8}" role="img" aria-label="Correlation between samples">
              {#each cor.names as nm, j (j)}
                <circle cx={LW + j * C + C / 2} cy={TH - 6} r="3.5" fill={conditionColor(cor.conds[j])} />
                <text class="hl" transform="translate({LW + j * C + C / 2 + 3} {TH - 14}) rotate(-60)">{nm}</text>
                <circle cx={8} cy={TH + j * C + C / 2} r="3.5" fill={conditionColor(cor.conds[j])} />
                <text class="hl" x={16} y={TH + j * C + C / 2 + 3.5}>{nm}</text>
              {/each}
              {#each cor.r as row, a (a)}
                {#each row as v, b (b)}
                  {@const na = Number.isNaN(v)}
                  {@const t = na ? 0 : Math.max(0, Math.min(1, (v - corLo) / (1 - corLo || 1)))}
                  <rect x={LW + b * C + 1} y={TH + a * C + 1} width={C - 2} height={C - 2} rx="3" class="cell" style:fill-opacity={na ? 0.04 : 0.12 + t * 0.88}><title>{cor.names[a]} vs {cor.names[b]}: {na ? 'not defined (a sample without variation, e.g. no counted reads)' : `r = ${dec(v, 3)}`}</title></rect>
                  <text class="cv" class:light={t > 0.6} x={LW + b * C + C / 2} y={TH + a * C + C / 2 + 3.5} text-anchor="middle">{na ? 'n/a' : dec(v, 2)}</text>
                {/each}
              {/each}
            </svg>
            <p class="interp">{corText}</p>
            <p class="hint">Pearson correlation on log2 normalised counts; darker = more similar.</p>
          {:else}
            <p class="hint">Needs at least two samples.</p>
          {/if}
        </div>
      </div>
      {/if}
    {/if}
  </div>
</section>

<style>
  .qc {
    height: 100%;
    min-height: 0;
    background: var(--surface);
    overflow: hidden;
  }
  .scroll {
    height: 100%;
    overflow-y: auto;
    padding: 6px 14px 20px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(640px, 100%), 1fr));
    column-gap: 28px;
    align-items: start;
  }
  .block {
    margin-bottom: 14px;
  }
  .full {
    grid-column: 1 / -1;
  }
  .block.two {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 1fr));
    gap: 24px;
  }
  h3 {
    font-size: 13.5px;
    margin: 8px 0 6px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .verdict,
  .interp {
    margin: 0 0 8px;
    font-size: 13px;
    max-width: 90ch;
  }
  table {
    border-collapse: collapse;
    font-size: 12.5px;
  }
  th {
    text-align: right;
    font-size: 11.5px;
    color: var(--ink-muted);
    font-weight: 700;
    padding: 4px 10px;
    border-bottom: 1px solid var(--line);
    cursor: help;
  }
  th:first-child,
  td:first-child {
    text-align: left;
  }
  td {
    padding: 4px 10px;
    border-bottom: 1px solid var(--line);
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  td i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 4px;
    margin-right: 6px;
  }
  td.v {
    cursor: help;
  }
  td.v::before {
    content: '';
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    margin-right: 6px;
    vertical-align: 1px;
  }
  td.good::before {
    background: #2e9d5b;
  }
  td.warn::before {
    background: #e0a020;
  }
  td.bad::before {
    background: #d64b3a;
  }
  td.bad {
    font-weight: 700;
  }
  .dim {
    color: var(--ink-muted);
    font-size: 11.5px;
  }
  .hint {
    font-size: 11.5px;
    color: var(--ink-muted);
    margin: 4px 0 0;
    max-width: 90ch;
  }
  svg {
    width: 100%;
    max-width: 420px;
    height: auto;
    display: block;
  }
  .ax {
    stroke: var(--line);
  }
  .axl,
  .pl {
    font-size: 11.5px;
    fill: var(--ink-muted);
  }
  .pl {
    fill: var(--ink);
  }
  circle {
    stroke: var(--surface);
    stroke-width: 1.5;
  }
  .heat {
    width: 100%;
    max-width: 520px;
    height: auto;
  }
  .hl {
    font-size: 11.5px;
    fill: var(--ink);
  }
  .cell {
    fill: var(--accent);
  }
  .cv {
    font-size: 11.5px;
    fill: var(--ink);
    font-variant-numeric: tabular-nums;
  }
  .cv.light {
    fill: var(--accent-ink);
  }
  .sp {
    flex: 1;
  }
  button.exp {
    height: 22px;
    padding: 0 7px;
    font-size: 11.5px;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
    font-size: 13px;
  }
</style>
