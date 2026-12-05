<script lang="ts">
  import { call, exportCsv } from '../lib/api';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { kindStyle } from '../lib/colors';
  import { num, strandSymbol } from '../lib/format';
  import type { TableRow } from '../lib/types';
  import HelpButton from './HelpButton.svelte';

  const ROW_H = 27;
  let rows = $state<TableRow[]>([]);
  let loadedKey = '';
  let text = $state('');
  let kind = $state('');
  let scope = $state<'all' | 'record'>('all');
  let sortKey = $state<keyof TableRow | ''>('');
  let sortDir = $state(1);
  let scroller: HTMLDivElement;
  let scrollTop = $state(0);
  let viewH = $state(200);

  $effect(() => {
    const g = app.genome;
    if (!g) return;
    const key = `${g.id}:${app.version}`;
    if (key === loadedKey) return;
    loadedKey = key;
    call<TableRow[]>('list_features', { genomeId: g.id }).then((r) => (rows = r));
  });

  const multi = $derived((app.genome?.records.length ?? 0) > 1);
  const kinds = $derived((app.genome?.kinds ?? []).filter(([k]) => k !== 'source'));

  // rows that the type and contig choices allow (the denominator of "N of M"):
  // 'source' features are never listed, and a gene drawn with its CDS counts once
  const base = $derived.by(() => {
    const merge = app.settings.mergeGenes;
    return rows.filter((r) => {
      if (r.kind === 'source' && kind !== 'source') return false;
      if (kind ? r.kind !== kind : merge && r.hasChild) return false;
      if (scope === 'record' && r.record !== app.record) return false;
      return true;
    });
  });
  const filtered = $derived.by(() => {
    const q = text.trim().toLowerCase();
    let list = base.filter((r) => {
      if (!q) return true;
      return (
        r.name.toLowerCase().includes(q) ||
        r.locusTag.toLowerCase().includes(q) ||
        r.gene.toLowerCase().includes(q) ||
        r.product.toLowerCase().includes(q)
      );
    });
    if (sortKey) {
      const k = sortKey;
      list = [...list].sort((a, b) => {
        const x = a[k] ?? '', y = b[k] ?? '';
        return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'en', { numeric: true })) * sortDir;
      });
    }
    return list;
  });

  const first = $derived(Math.max(0, Math.floor(scrollTop / ROW_H) - 5));
  const visible = $derived(filtered.slice(first, first + Math.ceil(viewH / ROW_H) + 10));

  function sortBy(k: keyof TableRow) {
    if (sortKey === k) {
      if (sortDir === 1) sortDir = -1;
      else {
        sortKey = '';
        sortDir = 1;
      }
    } else {
      sortKey = k;
      sortDir = 1;
    }
  }

  function arrow(k: keyof TableRow) {
    return sortKey === k ? (sortDir === 1 ? ' ↑' : ' ↓') : '';
  }

  // keep the selected row visible
  $effect(() => {
    const sel = app.selected;
    if (sel === null || !scroller) return;
    const i = filtered.findIndex((r) => r.id === sel);
    if (i < 0) return;
    const y = i * ROW_H;
    if (y < scroller.scrollTop || y > scroller.scrollTop + scroller.clientHeight - ROW_H * 2) {
      scroller.scrollTop = Math.max(0, y - scroller.clientHeight / 3);
    }
  });

  async function onExport() {
    const g = app.genome;
    if (!g) return;
    const base = g.name.replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
    try {
      const ids = filtered.length === rows.length ? undefined : filtered.map((r) => r.id);
      if (await exportCsv(g.id, `${base}_feature.csv`, ids)) notify(`Exported ${num(filtered.length)} features to CSV`);
    } catch (e) {
      notify(`Export failed: ${e}`, 'error');
    }
  }

  function open(r: TableRow) {
    focusFeature(r);
    recordPlace();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = filtered.findIndex((r) => r.id === app.selected);
    const j = Math.max(0, Math.min(filtered.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
    if (filtered[j]) open(filtered[j]);
  }
</script>

<section class="table" aria-label="Feature table">
  <div class="toolbar">
    <input type="search" placeholder="Filter by name, locus_tag, product" bind:value={text} aria-label="Filter the table" />
    <select bind:value={kind} aria-label="Feature type">
      <option value="">All types</option>
      {#each kinds as [k, n] (k)}
        <option value={k}>{kindStyle(k).label} ({num(n)})</option>
      {/each}
    </select>
    {#if multi}
      <select bind:value={scope} aria-label="Contig">
        <option value="all">All contigs</option>
        <option value="record">Only {app.genome?.records[app.record]?.name}</option>
      </select>
    {/if}
    <span class="count" title="Features listed / features of the chosen type and contig. Genes drawn together with their CDS are listed once (as the CDS).">{filtered.length === base.length ? `${num(base.length)} features` : `${num(filtered.length)} of ${num(base.length)}`}</span>
    <button onclick={onExport} disabled={!filtered.length}>Export CSV</button>
    <HelpButton id="features" />
  </div>
  <div class="head" class:multi role="row">
    {#if multi}<button onclick={() => sortBy('record')}>Contig{arrow('record')}</button>{/if}
    <button onclick={() => sortBy('kind')}>Type{arrow('kind')}</button>
    <button onclick={() => sortBy('name')}>Name{arrow('name')}</button>
    <button onclick={() => sortBy('locusTag')}>Locus tag{arrow('locusTag')}</button>
    <button onclick={() => sortBy('product')}>Product{arrow('product')}</button>
    <button class="r" onclick={() => sortBy('start')}>Start{arrow('start')}</button>
    <button class="r" onclick={() => sortBy('end')}>End{arrow('end')}</button>
    <button class="c" onclick={() => sortBy('strand')}>±{arrow('strand')}</button>
    <button class="r" onclick={() => sortBy('length')}>Length{arrow('length')}</button>
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    class="body"
    bind:this={scroller}
    bind:clientHeight={viewH}
    onscroll={() => (scrollTop = scroller.scrollTop)}
    onkeydown={onKey}
    tabindex="0"
    role="grid"
  >
    <div style:height="{filtered.length * ROW_H}px" style:position="relative">
      {#each visible as r, i (r.id)}
        <div
          class="row"
          class:multi
          class:sel={r.id === app.selected}
          style:top="{(first + i) * ROW_H}px"
          onclick={() => open(r)}
          role="row"
          tabindex="-1"
          onkeydown={() => {}}
        >
          {#if multi}<span class="dim ell">{app.genome?.records[r.record]?.name}</span>{/if}
          <span class="kind"><i style:background={kindStyle(r.kind).fill}></i>{r.kind}</span>
          <span class="ell strong">{r.name}</span>
          <span class="ell mono">{r.locusTag}</span>
          <span class="ell" class:dim={r.product === 'hypothetical protein'}>{r.product}{r.pseudo ? ' (pseudo)' : ''}</span>
          <span class="r num">{num(r.start + 1)}</span>
          <span class="r num">{num(r.end)}</span>
          <span class="c">{strandSymbol(r.strand)}</span>
          <span class="r num">{num(r.length)}</span>
        </div>
      {/each}
    </div>
    {#if rows.length && !filtered.length}
      <p class="none">No feature matches the filter.</p>
    {/if}
  </div>
</section>

<style>
  .table {
    overflow: hidden;
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--surface);
    border-top: 1px solid var(--line);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  .toolbar input {
    width: 260px;
    flex: 0 1 260px;
  }
  .toolbar select {
    flex: 0 1 auto;
    min-width: 0;
  }
  .count {
    white-space: nowrap;
    margin-left: auto;
    font-size: 12px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .head,
  .row {
    display: grid;
    grid-template-columns: 96px minmax(80px, 1fr) minmax(80px, 130px) minmax(120px, 2.4fr) 72px 72px 22px 58px;
    column-gap: 8px;
    align-items: center;
    padding: 0 12px;
  }
  .head.multi,
  .row.multi {
    grid-template-columns: minmax(80px, 1fr) 96px minmax(80px, 1fr) minmax(80px, 130px) minmax(120px, 2.4fr) 72px 72px 22px 58px;
  }
  .head {
    overflow: hidden;
    scrollbar-gutter: stable;
    height: 28px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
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
  }
  .head button:hover {
    color: var(--ink);
  }
  .body {
    scrollbar-gutter: stable;
    flex: 1;
    overflow-y: auto;
    position: relative;
    outline: none;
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
  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }
  .kind {
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
    overflow: hidden;
  }
  .kind i {
    width: 8px;
    height: 8px;
    border-radius: 2px;
    flex: none;
  }
  .r {
    text-align: right;
  }
  .head .r {
    text-align: right;
  }
  .c,
  .head .c {
    text-align: center;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .none {
    position: absolute;
    top: 10px;
    left: 14px;
    color: var(--ink-muted);
    font-size: 13px;
  }
</style>
