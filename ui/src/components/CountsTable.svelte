<script lang="ts">
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { saveText, saveXlsx } from '../lib/api';
  import { picks } from '../lib/selection.svelte';
  import ExpressionHeatmap from './ExpressionHeatmap.svelte';
  import { kindStyle } from '../lib/colors';
  import { num, dec } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import { rna, currentDe, conditionColor, conditions, normalizedAll, UNITS, UNIT_LABEL, type Unit } from '../lib/samples.svelte';

  const ROW_H = 27;
  let text = $state('');
  let kind = $state('');
  let sortKey = $state<string>('');
  let sortDir = $state(-1);
  let scroller = $state<HTMLDivElement>();
  let scrollTop = $state(0);
  let viewH = $state(200);

  const conds = $derived(conditions());
  // the comparison is shared with the Differential expression tab
  const numCond = $derived(rna.deB);
  const denCond = $derived(rna.deA);
  const hasAnti = $derived(!!rna.counts?.antisense?.some((a) => a));
  const contrast = $derived(currentDe());
  const de = $derived(contrast && contrast.a === denCond && contrast.b === numCond ? contrast : null);
  const UNIT_HINT: Record<Unit, string> = {
    cpm: 'CPM = reads per million counted reads. Corrects for sequencing depth: compare the same gene between samples.',
    tpm: 'TPM = length-corrected, each sample sums to one million. Compare different genes within a sample.',
    rpkm: 'RPKM = reads per kilobase of gene per million reads (FPKM for read pairs). Corrects for depth and gene length.',
    norm: 'Normalised counts = raw counts divided by the size factor of each sample (median of ratios, as in DESeq2): the values used by the test. Compare the same gene between samples.',
    tmm: 'CPM with TMM = counts per million after the trimmed-mean correction of edgeR, for libraries in which a few genes take most of the reads. Compare the same gene between samples.',
    raw: 'Raw counts = reads assigned to each gene. Depend on sequencing depth; statistical tests start from these.',
  };

  /** samples of the counts table, with their condition */
  const cols = $derived.by(() => {
    const c = rna.counts;
    if (!c) return [];
    return c.samples.map((s, j) => {
      const smp = rna.samples.find((x) => x.id === s.id);
      return { id: s.id, name: smp?.name ?? s.name, condition: smp?.condition ?? '', j };
    });
  });

  const values = $derived.by(() => {
    const c = rna.counts;
    if (!c) return [] as number[][];
    const lengths = c.features.map((f) => f.length);
    return normalizedAll(c.counts, lengths, rna.unit);
  });

  // CPM is used for the exploratory fold change whatever unit is shown
  const cpm = $derived.by(() => {
    const c = rna.counts;
    if (!c) return [] as number[][];
    const lengths = c.features.map((f) => f.length);
    return normalizedAll(c.counts, lengths, 'cpm');
  });

  function mean(arr: number[]) {
    return arr.length ? arr.reduce((a, b) => a + b, 0) / arr.length : 0;
  }

  const compare = $derived(conds.length >= 2);
  const rows = $derived.by(() => {
    const c = rna.counts;
    if (!c) return [];
    const numJ = cols.filter((x) => x.condition === numCond).map((x) => x.j);
    const denJ = cols.filter((x) => x.condition === denCond).map((x) => x.j);
    return c.features.map((f, i) => {
      const v = cols.map((x) => values[x.j][i]);
      const mNum = mean(numJ.map((j) => cpm[j][i]));
      const mDen = mean(denJ.map((j) => cpm[j][i]));
      const lfc = numJ.length && denJ.length ? Math.log2((mNum + 1) / (mDen + 1)) : NaN;
      let sense = 0, anti = 0;
      if (c.antisense)
        c.antisense.forEach((a, j) => {
          if (a) {
            anti += a[i];
            sense += c.counts[j][i];
          }
        });
      const antiPct = hasAnti && sense + anti >= 10 ? (anti / Math.max(1, sense)) * 100 : NaN;
      const di = de?.row.get(f.id);
      const padj = di === undefined ? null : de!.genes[di].padj;
      return { i, f, v, lfc, antiPct, padj, raw: c.counts.map((col) => col[i]) };
    });
  });

  const kinds = $derived([...new Set(rna.counts?.features.map((f) => f.kind) ?? [])]);

  const filtered = $derived.by(() => {
    const q = text.trim().toLowerCase();
    let list = rows.filter((r) => {
      if (kind && r.f.kind !== kind) return false;
      if (!q) return true;
      return r.f.label.toLowerCase().includes(q) || r.f.name.toLowerCase().includes(q) || r.f.product.toLowerCase().includes(q);
    });
    if (sortKey) {
      const key = sortKey;
      const val = (r: (typeof rows)[number]): number | string => {
        if (key === 'label') return r.f.label;
        if (key === 'product') return r.f.product;
        if (key === 'lfc') return isNaN(r.lfc) ? -Infinity : r.lfc;
        if (key === 'abslfc') return isNaN(r.lfc) ? -Infinity : Math.abs(r.lfc);
        if (key === 'anti') return isNaN(r.antiPct) ? -Infinity : r.antiPct;
        if (key === 'padj') return r.padj === null ? Infinity : -r.padj;
        return r.v[Number(key)] ?? 0;
      };
      list = [...list].sort((a, b) => {
        const x = val(a), y = val(b);
        return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'en', { numeric: true })) * sortDir;
      });
    }
    return list;
  });

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW_H) - 5));
  const visible = $derived(filtered.slice(first, first + Math.ceil(viewH / ROW_H) + 10));

  function sortBy(k: string) {
    if (sortKey === k) sortDir = -sortDir;
    else {
      sortKey = k;
      sortDir = k === 'label' || k === 'product' ? 1 : -1;
    }
  }
  function arrow(k: string) {
    return sortKey === k ? (sortDir === 1 ? ' ↑' : ' ↓') : '';
  }

  function fmt(v: number) {
    if (rna.unit === 'raw') return num(v);
    if (v === 0) return '0';
    if (v >= 100) return Math.round(v).toLocaleString('en-US');
    return v.toLocaleString('en-US', { maximumFractionDigits: v >= 10 ? 1 : 2 });
  }

  const gridCols = $derived(
    `minmax(110px, 1fr) minmax(130px, 1.6fr) repeat(${cols.length}, 72px)${compare ? ' 62px' : ''}${de ? ' 64px' : ''}${hasAnti ? ' 74px' : ''}`,
  );
  // minimum width of a row; the table scrolls sideways below it
  const minW = $derived(24 + 110 + 130 + cols.length * 72 + (compare ? 62 : 0) + (de ? 64 : 0) + (hasAnti ? 74 : 0) + (cols.length + 4) * 8);

  function baseName() {
    return (app.genome?.name ?? 'genome').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  }

  async function exportMatrix() {
    const c = rna.counts;
    if (!c) return;
    const lines = [['gene_id', ...cols.map((x) => x.name)].join('\t')];
    c.features.forEach((f, i) => lines.push([f.label, ...cols.map((x) => c.counts[x.j][i])].join('\t')));
    const batch = (id: number) => (rna.useBatch ? `,${rna.samples.find((s) => s.id === id)?.batch ?? ''}` : '');
    const sheet = [`sample,condition${rna.useBatch ? ',batch' : ''}`, ...cols.map((x) => `${x.name},${x.condition}${batch(x.id)}`)].join('\n');
    if (await saveText(`${baseName()}_counts.tsv`, lines.join('\n') + '\n', 'tsv', 'Count matrix')) {
      await saveText(`${baseName()}_samples.csv`, sheet + '\n', 'csv', 'Sample sheet');
      notify('Exported the raw count matrix and the sample sheet, ready for DESeq2 or edgeR');
    }
  }

  let heatmap = $state(false);
  /** one workbook with every unit for all genes and samples */
  async function exportAllUnits() {
    const c = rna.counts;
    if (!c) return;
    const lengths = c.features.map((f) => f.length);
    const head = ['Locus tag', 'Gene', 'Type', 'Product', 'Length (bp)', ...cols.map((x) => x.name)];
    const sheet = (u: Unit) => { const v = normalizedAll(c.counts, lengths, u); return c.features.map((f, i) => [f.label, f.name === f.label ? '' : f.name, f.kind, f.product, f.length, ...cols.map((x) => (u === 'raw' ? v[x.j][i] : +v[x.j][i].toFixed(3)))] as (string | number)[]); };
    const order: Unit[] = ['raw', 'norm', 'tmm', 'cpm', 'tpm', 'rpkm'];
    const name: Record<Unit, string> = { raw: 'Raw counts', norm: 'Normalised (DESeq2)', tmm: 'CPM with TMM (edgeR)', cpm: 'CPM', tpm: 'TPM', rpkm: 'RPKM' };
    const samples = cols.map((x) => { const s = c.samples[x.j]; return [x.name, x.condition, s.library, s.fragments] as (string | number)[]; });
    const notes = order.map((u) => [name[u], UNIT_HINT[u]]);
    const ok = await saveXlsx(`${baseName()}_expression_all_units.xlsx`, name.raw, head, sheet('raw'), [...order.slice(1).map((u) => [name[u], head, sheet(u)] as [string, string[], (string | number)[][]]), ['Samples', ['Sample', 'Condition', 'Library', 'Fragments counted'], samples], ['Read me', ['Sheet', 'What the values are'], notes]]);
    if (ok) notify(`Excel saved: ${num(c.features.length)} genes, ${cols.length} samples, 6 units`);
  }
  async function exportTable() {
    const head = ['gene_id', 'name', 'type', 'product', ...cols.map((x) => `${x.name} (${UNIT_LABEL[rna.unit]})`)];
    if (compare) head.push(`log2FC ${numCond} vs ${denCond} (exploratory)`);
    if (de) head.push('padj');
    if (hasAnti) head.push('antisense %');
    const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    const lines = [head.map(esc).join(',')];
    for (const r of filtered) {
      const row = [r.f.label, r.f.name, r.f.kind, r.f.product, ...r.v.map((v) => String(Math.round(v * 1000) / 1000))];
      if (compare) row.push(isNaN(r.lfc) ? '' : r.lfc.toFixed(3));
      if (de) row.push(r.padj === null ? '' : String(r.padj));
      if (hasAnti) row.push(isNaN(r.antiPct) ? '' : r.antiPct.toFixed(1));
      lines.push(row.map(esc).join(','));
    }
    if (await saveText(`${baseName()}_expression_${rna.unit}.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${num(filtered.length)} rows`);
  }

  function open(r: (typeof rows)[number]) {
    focusFeature({ id: r.f.id, record: r.f.record, start: r.f.start, end: r.f.end });
    recordPlace();
  }

  function lfcColor(l: number) {
    if (isNaN(l) || Math.abs(l) < 1) return '';
    return l > 0 ? 'up' : 'down';
  }
</script>

<section class="table" aria-label="Gene expression">
  {#if !rna.counts}
    <p class="none">
      {rna.samples.some((s) => s.status === 'running') ? 'Reading the BAM files…' : 'Add BAM files in the Samples tab on the left to see how many reads fall on each gene.'}
      <HelpButton id="rnaseq-basics" label="What is RNA-seq?" />
    </p>
  {:else}
    <div class="toolbar">
      <input type="search" placeholder="Filter by gene or product" bind:value={text} aria-label="Filter genes" />
      <select bind:value={kind} aria-label="Feature type">
        <option value="">All types</option>
        {#each kinds as k (k)}<option value={k}>{kindStyle(k).label}</option>{/each}
      </select>
      <select bind:value={rna.unit} aria-label="Unit">
        {#each UNITS as u (u)}<option value={u}>{UNIT_LABEL[u]}</option>{/each}
      </select>
      {#if compare}
        <label class="cmp">
          Compare
          <select bind:value={rna.deB}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select>
          vs
          <select bind:value={rna.deA}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select>
        </label>
      {/if}
      <span class="count">{num(filtered.length)} genes</span>
      <button onclick={() => (heatmap = true)} disabled={!picks.ids.length} title={picks.ids.length ? 'Heatmap of the selected genes in every sample' : 'Tick some genes in the Genes list first'}>Plot selected</button>
      <select class="exp" aria-label="Export" title="Save the expression values" onchange={(e) => { const v = e.currentTarget.value; e.currentTarget.value = ''; if (v === 'all') void exportAllUnits(); else if (v === 'table') void exportTable(); else if (v === 'deseq') void exportMatrix(); }}>
        <option value="">Export…</option>
        <option value="all">Excel with all units (raw, normalised, CPM, TPM, RPKM)</option>
        <option value="table">This table as shown</option>
        <option value="deseq">Raw counts and sample sheet for DESeq2 / edgeR</option>
      </select>
      <HelpButton id="counting" label="How are reads counted?" />
    </div>
    <p class="explain">
      {UNIT_HINT[rna.unit]} <HelpButton id="normalization" />
      {#if compare}<span> log2FC: 1 = twice as high in {numCond}, −1 = half; exploratory (mean CPM){de ? ', padj from the test' : ''}.</span>{/if}
      {#if hasAnti}<span> Antisense: reads on the opposite strand, as % of the gene's own reads.</span>{/if}
    </p>
    <div class="hscroll">
    <div class="head" style:grid-template-columns={gridCols} style:min-width="{minW}px">
      <button onclick={() => sortBy('label')}>Gene{arrow('label')}</button>
      <button onclick={() => sortBy('product')}>Product{arrow('product')}</button>
      {#each cols as c (c.id)}
        <button class="r" onclick={() => sortBy(String(c.j))} title="{c.name} ({c.condition})">
          <i style:background={conditionColor(c.condition)}></i>{c.name}{arrow(String(c.j))}
        </button>
      {/each}
      {#if compare}<button class="r" onclick={() => sortBy('lfc')} title="Exploratory log2 fold change on mean CPM (+1). For statistics see the Differential expression tab.">log2FC{arrow('lfc')}</button>{/if}
      {#if de}<button class="r" onclick={() => sortBy('padj')} title="Adjusted p-value from the differential expression test">padj{arrow('padj')}</button>{/if}
      {#if hasAnti}<button class="r" onclick={() => sortBy('anti')} title="Reads on the opposite strand as % of the gene's own reads (stranded samples)">Antisense{arrow('anti')}</button>{/if}
    </div>
    <div class="body" bind:this={scroller} bind:clientHeight={viewH} onscroll={() => (scrollTop = scroller?.scrollTop ?? 0)} style:min-width="{minW}px">
      <div style:height="{filtered.length * ROW_H}px" style:position="relative">
        {#each visible as r, k (r.f.id)}
          <div
            class="row"
            class:sel={r.f.id === app.selected}
            style:top="{(first + k) * ROW_H}px"
            style:grid-template-columns={gridCols}
            onclick={() => open(r)}
            onkeydown={() => {}}
            role="row"
            tabindex="-1"
          >
            <span class="ell strong"><i style:background={kindStyle(r.f.kind).fill}></i>{r.f.label}{r.f.name !== r.f.label ? ` · ${r.f.name}` : ''}</span>
            <span class="ell" class:dim={r.f.product === 'hypothetical protein'}>{r.f.product}</span>
            {#each r.v as v, j (j)}<span class="r num" title="{num(r.raw[j])} reads">{fmt(v)}</span>{/each}
            {#if compare}<span class="r num lfc {lfcColor(r.lfc)}">{isNaN(r.lfc) ? '' : r.lfc.toLocaleString('en-US', { maximumFractionDigits: 2, minimumFractionDigits: 2 })}</span>{/if}
            {#if de}<span class="r num" class:sig={r.padj !== null && r.padj < rna.fdr}>{r.padj === null ? '—' : r.padj < 0.001 ? r.padj.toExponential(1) : dec(r.padj, 3)}</span>{/if}
            {#if hasAnti}<span class="r num" class:hi={r.antiPct > 20}>{isNaN(r.antiPct) ? '' : `${dec(r.antiPct, 1)}%`}</span>{/if}
          </div>
        {/each}
      </div>
    </div>
    </div>
  {/if}
</section>

{#if heatmap}<ExpressionHeatmap onclose={() => (heatmap = false)} />{/if}

<style>
  .table {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    overflow: hidden;
    background: var(--surface);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
  }
  .toolbar input {
    width: 200px;
  }
  .explain {
    margin: 0;
    padding: 5px 12px 6px;
    font-size: 12px;
    color: var(--ink-muted);
    border-bottom: 1px solid var(--line);
    line-height: 1.45;
  }
  .sig {
    font-weight: 700;
  }
  .hi {
    color: var(--warn, #b26b00);
    font-weight: 600;
  }
  .cmp {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12.5px;
    color: var(--ink-muted);
  }
  .count {
    margin-left: auto;
    font-size: 12px;
    color: var(--ink-muted);
    white-space: nowrap;
  }
  .head,
  .row {
    display: grid;
    column-gap: 8px;
    align-items: center;
    padding: 0 12px;
  }
  .head {
    height: 28px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
    overflow: hidden;
    scrollbar-gutter: stable;
  }
  .head button {
    height: auto;
    border: none;
    background: none;
    padding: 0;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-muted);
    text-align: left;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .head button.r {
    text-align: right;
  }
  .head i,
  .row i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    margin-right: 5px;
    vertical-align: 0;
  }
  .hscroll {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
    overflow-y: hidden;
    display: flex;
    flex-direction: column;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable;
  }
  .row {
    position: absolute;
    left: 0;
    right: 0;
    height: 27px;
    font-size: 12.5px;
    cursor: pointer;
    border-bottom: 1px solid var(--line-soft);
  }
  .row:hover {
    background: var(--hover);
  }
  .row.sel {
    background: var(--selected-bg);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .strong {
    font-weight: 700;
  }
  .dim {
    color: var(--ink-muted);
  }
  .r {
    text-align: right;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .lfc.up {
    color: #b8401f;
    font-weight: 700;
  }
  .lfc.down {
    color: #2a62b8;
    font-weight: 700;
  }
  :global([data-theme='dark']) .lfc.up {
    color: #f08a6b;
  }
  :global([data-theme='dark']) .lfc.down {
    color: #7fb0f5;
  }
  .none {
    padding: 14px;
    color: var(--ink-muted);
    font-size: 13px;
  }
  .exp { max-width: 110px; }
</style>
