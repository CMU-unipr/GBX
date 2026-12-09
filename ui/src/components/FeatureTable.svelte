<script lang="ts">
  import { call, exportCsv } from '../lib/api';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { kindStyle } from '../lib/colors';
  import { num, strandSymbol } from '../lib/format';
  import type { TableRow } from '../lib/types';
  import HelpButton from './HelpButton.svelte';
  import { picks, setPicks, togglePick, clearPicks, openFeatureMenu, saveFasta, listHooks, addKey } from '../lib/selection.svelte';

  const ROW_H = 27;
  let rows = $state<TableRow[]>([]);
  let loadedKey = '';
  let text = $state('');
  let kind = $state('');
  // the list follows the contig in view (like Artemis); "All contigs" lists everything
  let scope = $state<'all' | 'record'>('record');
  /** scroll the list to the genes in view whenever the view moves */
  let follow = $state(true);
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
  const showContig = $derived(multi && scope === 'all');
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

  const inView = (r: TableRow) => r.record === app.record && r.end > app.start && r.start < app.end;
  const byPosition = $derived(!sortKey || sortKey === 'start');
  $effect(() => {
    void app.start;
    void app.end;
    void app.record;
    if (!follow || !scroller || !byPosition) return;
    const i = filtered.findIndex(inView);
    if (i < 0) return;
    const y = i * ROW_H;
    // only when the genes in view are out of sight, so a manual scroll is not fought
    const n = filtered.slice(i).findIndex((r) => !inView(r));
    const last = (n < 0 ? filtered.length : i + n) * ROW_H;
    if (y > scroller.scrollTop + scroller.clientHeight - ROW_H || last < scroller.scrollTop + ROW_H) {
      scroller.scrollTop = Math.max(0, y - ROW_H);
    }
  });

  function rowClick(e: MouseEvent, r: TableRow) {
    if (addKey(e)) {
      togglePick(r.id);
      return;
    }
    if (e.shiftKey && picks.anchor !== null) {
      const a = filtered.findIndex((x) => x.id === picks.anchor);
      const b = filtered.findIndex((x) => x.id === r.id);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        setPicks(filtered.slice(lo, hi + 1).map((x) => x.id), picks.anchor);
        return;
      }
    }
    setPicks([r.id]);
    open(r);
  }
  function selectAll() {
    setPicks(filtered.map((r) => r.id), filtered[0]?.id ?? null);
  }
  $effect(() => {
    listHooks.selectAll = selectAll;
    return () => {
      if (listHooks.selectAll === selectAll) listHooks.selectAll = null;
    };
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
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      selectAll();
      return;
    }
    if (e.key === 'Escape' && picks.ids.length > 1) {
      e.preventDefault();
      clearPicks();
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = filtered.findIndex((r) => r.id === app.selected);
    const j = Math.max(0, Math.min(filtered.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
    if (filtered[j]) {
      if (e.shiftKey) setPicks([...picks.ids, filtered[j].id], picks.anchor);
      else setPicks([filtered[j].id]);
      open(filtered[j]);
    }
  }
</script>

<section class="table" aria-label="Gene list">
  <div class="toolbar">
    <input type="search" placeholder="Filter by name, locus_tag, product" bind:value={text} aria-label="Filter the gene list" />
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
    <label class="follow" title="Scroll the list to the genes shown in the genome view whenever the view moves"><input type="checkbox" bind:checked={follow} /> Follow the view</label>
    <span class="count" title="Features listed / features of the chosen type and contig. Genes drawn together with their CDS are listed once (as the CDS).">{filtered.length === base.length ? `${num(base.length)} features` : `${num(filtered.length)} of ${num(base.length)}`}</span>
    <button onclick={onExport} disabled={!filtered.length} title="Save the listed features as a table (CSV) for Excel">Export CSV</button>
    <HelpButton id="features" />
  </div>
  {#if picks.ids.length}
    <div class="selbar" role="status">
      <b>{num(picks.ids.length)} selected</b>
      <span class="dim hint">Ctrl/⌘-click adds or removes, Shift-click selects a range, Ctrl/⌘+A all listed, right-click for more</span>
      <span class="sp"></span>
      <button onclick={() => saveFasta(picks.ids, 'dna')} title="Save the selected features as a nucleotide multi-FASTA file">Save DNA FASTA</button>
      <button onclick={() => saveFasta(picks.ids, 'protein')} title="Save the proteins of the selected CDS as a multi-FASTA file">Save protein FASTA</button>
      <button class="icon sm" onclick={clearPicks} aria-label="Clear selection" title="Clear selection">×</button>
    </div>
  {/if}
  <div class="head" class:multi={showContig} role="row">
    {#if showContig}<button onclick={() => sortBy('record')}>Contig{arrow('record')}</button>{/if}
    <button onclick={() => sortBy('locusTag')}>Locus tag{arrow('locusTag')}</button>
    <button onclick={() => sortBy('name')}>Gene{arrow('name')}</button>
    <button onclick={() => sortBy('product')}>Product (function){arrow('product')}</button>
    <button class="r" onclick={() => sortBy('start')}>Start{arrow('start')}</button>
    <button class="r" onclick={() => sortBy('end')}>End{arrow('end')}</button>
    <button class="c" onclick={() => sortBy('strand')}>±{arrow('strand')}</button>
    <button class="r" onclick={() => sortBy('length')}>Length{arrow('length')}</button>
    <button onclick={() => sortBy('kind')}>Type{arrow('kind')}</button>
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
          class:multi={showContig}
          class:sel={r.id === app.selected}
          class:pick={picks.ids.includes(r.id)}
          class:inview={follow && inView(r)}
          style:top="{(first + i) * ROW_H}px"
          onclick={(e) => rowClick(e, r)}
          oncontextmenu={(e) => openFeatureMenu(e, r.id, 'list')}
          role="row"
          tabindex="-1"
          aria-selected={picks.ids.includes(r.id)}
          onkeydown={() => {}}
        >
          {#if showContig}<span class="dim ell">{app.genome?.records[r.record]?.name}</span>{/if}
          <span class="ell mono lt"><i style:background={kindStyle(r.kind).fill}></i>{r.locusTag || r.name}</span>
          <span class="ell strong">{r.locusTag && r.name !== r.locusTag ? r.name : ''}</span>
          <span class="ell" class:dim={r.product === 'hypothetical protein'} title={r.product}>{r.product}{r.pseudo ? ' (pseudo)' : ''}</span>
          <span class="r num">{num(r.start + 1)}</span>
          <span class="r num">{num(r.end)}</span>
          <span class="c">{strandSymbol(r.strand)}</span>
          <span class="r num">{num(r.length)}</span>
          <span class="dim ell">{r.kind}</span>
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
  .toolbar input[type='search'] {
    width: 260px;
    flex: 0 1 260px;
    min-width: 130px;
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
    grid-template-columns: minmax(110px, 150px) minmax(50px, 90px) minmax(160px, 1fr) 76px 76px 22px 64px minmax(60px, 90px);
    column-gap: 8px;
    align-items: center;
    padding: 0 12px;
  }
  .head.multi,
  .row.multi {
    grid-template-columns: minmax(80px, 140px) minmax(110px, 150px) minmax(50px, 90px) minmax(160px, 1fr) 76px 76px 22px 64px minmax(60px, 90px);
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
  .row.inview {
    background: color-mix(in oklab, var(--accent) 6%, transparent);
    box-shadow: inset 3px 0 0 color-mix(in oklab, var(--accent) 45%, transparent);
  }
  .row.pick {
    background: color-mix(in oklab, var(--accent) 22%, transparent);
  }
  .lt i {
    display: inline-block;
    width: 8px;
    height: 8px;
    border-radius: 2px;
    margin-right: 6px;
  }
  .follow {
    display: flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    white-space: nowrap;
  }
  .selbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 10px;
    border-bottom: 1px solid var(--line);
    background: color-mix(in oklab, var(--accent) 10%, var(--surface));
    font-size: 12.5px;
  }
  .selbar b {
    white-space: nowrap;
  }
  .selbar .sp {
    flex: 1;
  }
  .selbar .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .selbar button {
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
  }
</style>
