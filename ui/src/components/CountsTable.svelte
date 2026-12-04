<script lang="ts">
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { saveText } from '../lib/api';
  import { kindStyle } from '../lib/colors';
  import { num } from '../lib/format';
  import { rna, conditionColor, conditions, normalized, UNIT_LABEL, type Unit } from '../lib/samples.svelte';

  const ROW_H = 27;
  let text = $state('');
  let kind = $state('');
  let sortKey = $state<string>('');
  let sortDir = $state(-1);
  let numCond = $state('');
  let denCond = $state('');
  let scroller = $state<HTMLDivElement>();
  let scrollTop = $state(0);
  let viewH = $state(200);

  const conds = $derived(conditions());
  $effect(() => {
    // default comparison: second condition vs first
    if (conds.length >= 2) {
      if (!conds.includes(denCond)) denCond = conds[0];
      if (!conds.includes(numCond) || numCond === denCond) numCond = conds.find((c) => c !== denCond) ?? conds[1];
    }
  });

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
    return c.counts.map((col) => normalized(col, lengths, rna.unit));
  });

  // CPM is used for the exploratory fold change whatever unit is shown
  const cpm = $derived.by(() => {
    const c = rna.counts;
    if (!c) return [] as number[][];
    const lengths = c.features.map((f) => f.length);
    return c.counts.map((col) => normalized(col, lengths, 'cpm'));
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
      return { i, f, v, lfc, raw: c.counts.map((col) => col[i]) };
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
        return r.v[Number(key)] ?? 0;
      };
      list = [...list].sort((a, b) => {
        const x = val(a), y = val(b);
        return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'it', { numeric: true })) * sortDir;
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
    if (v >= 100) return Math.round(v).toLocaleString('it-IT');
    return v.toLocaleString('it-IT', { maximumFractionDigits: v >= 10 ? 1 : 2 });
  }

  const gridCols = $derived(`minmax(110px, 1fr) minmax(140px, 1.6fr) repeat(${cols.length}, 78px)${compare ? ' 74px' : ''}`);

  function baseName() {
    return (app.genome?.name ?? 'genoma').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  }

  async function exportMatrix() {
    const c = rna.counts;
    if (!c) return;
    const lines = [['gene_id', ...cols.map((x) => x.name)].join('\t')];
    c.features.forEach((f, i) => lines.push([f.label, ...cols.map((x) => c.counts[x.j][i])].join('\t')));
    const sheet = ['sample,condition', ...cols.map((x) => `${x.name},${x.condition}`)].join('\n');
    if (await saveText(`${baseName()}_conteggi.tsv`, lines.join('\n') + '\n', 'tsv', 'Matrice dei conteggi')) {
      await saveText(`${baseName()}_campioni.csv`, sheet + '\n', 'csv', 'Foglio campioni');
      notify('Esportati la matrice dei conteggi grezzi e il foglio campioni, pronti per DESeq2 o edgeR');
    }
  }

  async function exportTable() {
    const head = ['gene_id', 'nome', 'tipo', 'prodotto', ...cols.map((x) => `${x.name} (${UNIT_LABEL[rna.unit]})`)];
    if (compare) head.push(`log2FC ${numCond} vs ${denCond} (esplorativo)`);
    const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    const lines = [head.map(esc).join(',')];
    for (const r of filtered) {
      const row = [r.f.label, r.f.name, r.f.kind, r.f.product, ...r.v.map((v) => String(Math.round(v * 1000) / 1000))];
      if (compare) row.push(isNaN(r.lfc) ? '' : r.lfc.toFixed(3));
      lines.push(row.map(esc).join(','));
    }
    if (await saveText(`${baseName()}_espressione_${rna.unit}.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Esportate ${num(filtered.length)} righe`);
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

<section class="table" aria-label="Conteggi per gene">
  {#if !rna.counts}
    <p class="none">
      {rna.samples.some((s) => s.status === 'running') ? 'Analisi dei BAM in corso…' : 'Aggiungi dei BAM dal pannello Campioni per vedere i conteggi per gene.'}
    </p>
  {:else}
    <div class="toolbar">
      <input type="search" placeholder="Filtra per gene o prodotto" bind:value={text} aria-label="Filtra conteggi" />
      <select bind:value={kind} aria-label="Tipo">
        <option value="">Tutti i tipi</option>
        {#each kinds as k (k)}<option value={k}>{kindStyle(k).label}</option>{/each}
      </select>
      <select bind:value={rna.unit} aria-label="Unità">
        {#each ['cpm', 'tpm', 'rpkm', 'raw'] as u (u)}<option value={u}>{UNIT_LABEL[u as Unit]}</option>{/each}
      </select>
      {#if compare}
        <label class="cmp">
          Confronto
          <select bind:value={numCond}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select>
          vs
          <select bind:value={denCond}>{#each conds as c (c)}<option value={c}>{c}</option>{/each}</select>
        </label>
      {/if}
      <span class="count">{num(filtered.length)} geni</span>
      <button onclick={exportTable}>Esporta tabella</button>
      <button onclick={exportMatrix} title="Conteggi grezzi + foglio campioni per DESeq2 o edgeR">Esporta per DESeq2</button>
    </div>
    <div class="head" style:grid-template-columns={gridCols}>
      <button onclick={() => sortBy('label')}>Gene{arrow('label')}</button>
      <button onclick={() => sortBy('product')}>Prodotto{arrow('product')}</button>
      {#each cols as c (c.id)}
        <button class="r" onclick={() => sortBy(String(c.j))} title="{c.name} ({c.condition})">
          <i style:background={conditionColor(c.condition)}></i>{c.name}{arrow(String(c.j))}
        </button>
      {/each}
      {#if compare}<button class="r" onclick={() => sortBy('lfc')} title="log2 fold change esplorativo, su CPM medi (+1). Per la statistica usa DESeq2.">log2FC{arrow('lfc')}</button>{/if}
    </div>
    <div class="body" bind:this={scroller} bind:clientHeight={viewH} onscroll={() => (scrollTop = scroller?.scrollTop ?? 0)}>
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
            {#each r.v as v, j (j)}<span class="r num" title="{num(r.raw[j])} read">{fmt(v)}</span>{/each}
            {#if compare}<span class="r num lfc {lfcColor(r.lfc)}">{isNaN(r.lfc) ? '' : r.lfc.toLocaleString('it-IT', { maximumFractionDigits: 2, minimumFractionDigits: 2 })}</span>{/if}
          </div>
        {/each}
      </div>
    </div>
  {/if}
</section>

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
  .body {
    flex: 1;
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
</style>
