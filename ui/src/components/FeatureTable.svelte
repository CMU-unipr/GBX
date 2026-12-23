<script lang="ts">
  import { batchDomains, domainBatch } from '../lib/online.svelte';
  import { currentHits, clearHits } from '../lib/tools.svelte';
  import { call, exportCsv } from '../lib/api';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { kindStyle } from '../lib/colors';
  import { num, strandSymbol } from '../lib/format';
  import type { TableRow } from '../lib/types';
  import HelpButton from './HelpButton.svelte';
  import { picks, setPicks, togglePick, clearPicks, openFeatureMenu, saveFasta, saveTable, listHooks, addKey, geneTools } from '../lib/selection.svelte';
  import SelectFromList from './SelectFromList.svelte';
  import { searchSimilar } from '../lib/homology.svelte';

  const ROW_H = 27;
  let rows = $state<TableRow[]>([]);
  let loadedKey = '';
  let text = $state('');
  let kind = $state('');
  // the list follows the contig in view (like Artemis); "All contigs" lists everything
  let scope = $state<'all' | 'record'>('record');
  /** scroll the list to the genes in view whenever the view moves */
  let follow = $state(true);
  /** show only the ticked genes */
  let onlyPicked = $state(false);
  let listOpen = $state(false);
  const hitInfo = $derived(currentHits());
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
  const pickSet = $derived(new Set(picks.ids));
  $effect(() => {
    if (!picks.ids.length) onlyPicked = false;
  });
  const base = $derived.by(() => {
    const merge = app.settings.mergeGenes;
    return rows.filter((r) => {
      if (r.kind === 'source' && kind !== 'source') return false;
      if (kind ? r.kind !== kind : merge && r.hasChild) return false;
      if (scope === 'record' && r.record !== app.record) return false;
      if (onlyPicked && !pickSet.has(r.id)) return false;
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

  // A plain click shows the gene; ticks (the selection) change only with the
  // checkbox, Ctrl/⌘-click, Shift-click, Ctrl/⌘+A or "Select from a list".
  function rowClick(e: MouseEvent, r: TableRow) {
    if (addKey(e)) {
      // the gene shown so far joins the selection too, so click + Ctrl-click selects two
      if (!picks.ids.length && app.selected !== null && app.selected !== r.id && filtered.some((x) => x.id === app.selected)) setPicks([app.selected]);
      togglePick(r.id);
      return;
    }
    const anchor = picks.anchor ?? app.selected;
    if (e.shiftKey && anchor !== null) {
      const a = filtered.findIndex((x) => x.id === anchor);
      const b = filtered.findIndex((x) => x.id === r.id);
      if (a >= 0 && b >= 0) {
        const [lo, hi] = a < b ? [a, b] : [b, a];
        setPicks([...picks.ids, ...filtered.slice(lo, hi + 1).map((x) => x.id)], anchor);
        return;
      }
    }
    open(r);
  }
  function tick(e: Event, r: TableRow) {
    e.stopPropagation();
    togglePick(r.id);
  }
  const allTicked = $derived(filtered.length > 0 && filtered.every((r) => pickSet.has(r.id)));
  const someTicked = $derived(!allTicked && filtered.some((r) => pickSet.has(r.id)));
  function tickAll() {
    if (allTicked) {
      const out = new Set(filtered.map((r) => r.id));
      setPicks(picks.ids.filter((id) => !out.has(id)));
    } else setPicks([...picks.ids, ...filtered.map((r) => r.id)]);
  }
  /** go to the previous/next ticked gene along the genome */
  function stepPick(dir: 1 | -1) {
    const list = rows.filter((r) => pickSet.has(r.id)).sort((a, b) => a.record - b.record || a.start - b.start);
    if (!list.length) return;
    const cur = list.findIndex((r) => r.id === app.selected);
    let j: number;
    if (cur >= 0) j = (cur + dir + list.length) % list.length;
    else {
      const mid = (app.start + app.end) / 2;
      const after = list.findIndex((r) => r.record > app.record || (r.record === app.record && r.start > mid));
      j = dir === 1 ? (after < 0 ? 0 : after) : (after <= 0 ? list.length - 1 : after - 1);
    }
    if (scope === 'record' && list[j].record !== app.record) scope = 'all';
    open(list[j]);
  }
  /** ticks the genes named in a pasted or loaded list; returns what was not found */
  function selectNames(names: string[], add: boolean): { found: number; missing: string[]; contigs: number } {
    const index = new Map<string, number[]>();
    const put = (k: string, id: number) => {
      if (!k) return;
      const key = k.toLowerCase();
      const v = index.get(key);
      if (v) v.push(id);
      else index.set(key, [id]);
    };
    // genes drawn together with their CDS are listed once (as the CDS): match the listed row
    const listed = rows.filter((r) => r.kind !== 'source' && !(app.settings.mergeGenes && r.hasChild));
    for (const r of listed) {
      put(r.locusTag, r.id);
      if (r.gene) put(r.gene, r.id);
      if (r.name && r.name !== r.locusTag) put(r.name, r.id);
    }
    const ids: number[] = [];
    const missing: string[] = [];
    for (const n of names) {
      const hit = index.get(n.toLowerCase());
      if (hit) ids.push(...hit);
      else missing.push(n);
    }
    setPicks(add ? [...picks.ids, ...ids] : ids);
    const recs = new Set(listed.filter((r) => ids.includes(r.id)).map((r) => r.record));
    if (recs.size > 1 || (recs.size === 1 && !recs.has(app.record))) scope = 'all';
    if (ids.length) {
      onlyPicked = true;
      sortKey = '';
      const firstRow = listed.filter((r) => ids.includes(r.id)).sort((a, b) => a.record - b.record || a.start - b.start)[0];
      if (firstRow) open(firstRow);
    }
    return { found: new Set(ids).size, missing, contigs: recs.size };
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
    if (e.key === 'Escape' && picks.ids.length) {
      e.preventDefault();
      clearPicks();
      return;
    }
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const i = filtered.findIndex((r) => r.id === app.selected);
    const j = Math.max(0, Math.min(filtered.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)));
    if (filtered[j]) {
      if (e.shiftKey) setPicks([...picks.ids, filtered[i]?.id ?? filtered[j].id, filtered[j].id], picks.anchor);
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
    <button onclick={() => (listOpen = true)} title="Paste or open a list of locus tags (or gene names): those genes are ticked and highlighted in the genome view">Select from a list…</button>
    <label class="follow" title="Scroll the list to the genes shown in the genome view whenever the view moves"><input type="checkbox" bind:checked={follow} /> Follow the view</label>
    <span class="count" title="Features listed / features of the chosen type and contig. Genes drawn together with their CDS are listed once (as the CDS).">{filtered.length === base.length ? `${num(base.length)} features` : `${num(filtered.length)} of ${num(base.length)}`}</span>
    <button onclick={onExport} disabled={!filtered.length} title="Save the listed features as a table (CSV) for Excel">Export CSV</button>
    <HelpButton id="features" />
  </div>
  {#if picks.ids.length}
    <div class="selbar" role="status">
      <b>{num(picks.ids.length)} selected</b>
      <button class="icon sm" onclick={() => stepPick(-1)} title="Previous selected gene along the genome" aria-label="Previous selected gene">◀</button>
      <button class="icon sm" onclick={() => stepPick(1)} title="Next selected gene along the genome (to look at its neighbours)" aria-label="Next selected gene">▶</button>
      <label class="follow" title="List only the selected genes"><input type="checkbox" bind:checked={onlyPicked} /> Only selected</label>
      <span class="sp"></span>
      <button onclick={() => saveFasta(picks.ids, 'dna')} title="Save the selected genes as one nucleotide multi-FASTA file">DNA FASTA</button>
      <button onclick={() => saveFasta(picks.ids, 'protein')} title="Save the proteins of the selected genes (CDS) as one multi-FASTA file">Protein FASTA</button>
      <button onclick={() => saveTable(picks.ids, 'xlsx')} title="Save an Excel table of the selected genes: locus tag, gene, product, position, length, DNA and protein sequence (right-click for CSV)" oncontextmenu={(e) => { e.preventDefault(); void saveTable(picks.ids, 'csv'); }}>Table (Excel)</button>
      <button onclick={() => searchSimilar(picks.ids, 'protein')} title="Find similar proteins (BLAST-like, on this computer) in this and the other open genomes">Find similar</button>
      <button onclick={() => (domainBatch.running ? (domainBatch.stop = true) : batchDomains(picks.ids))} title="Look up the protein domains of the selected genes in InterPro and save one Excel file. Online: only a fingerprint of each protein is sent, not the sequence. Up to 300 genes at a time.">{domainBatch.running ? `Domains ${domainBatch.done}/${domainBatch.total} (stop)` : 'Domains (online)'}</button>
      <button onclick={() => (geneTools.primers = [...picks.ids])} title="Design the best primer pair for each selected gene, checked on the whole genome">Primers</button>
      <button class="icon sm" onclick={clearPicks} aria-label="Clear selection" title="Clear the selection (Esc)">×</button>
    </div>
  {:else}
    <p class="tiphint">Tick the box of a gene to select it (or Ctrl/⌘-click, Shift-click for a range): selected genes can be saved together as one multi-FASTA or an Excel table, and are framed in amber in the genome view. Right-click a gene for more.</p>
  {/if}
  <div class="head" class:multi={showContig} class:hits={!!hitInfo} role="row">
    <span class="ck"><input type="checkbox" checked={allTicked} indeterminate={someTicked} onchange={tickAll} disabled={!filtered.length} aria-label="Select all listed genes" title="Select / deselect all listed genes (Ctrl/⌘+A)" /></span>
    {#if showContig}<button onclick={() => sortBy('record')}>Contig{arrow('record')}</button>{/if}
    <button onclick={() => sortBy('locusTag')}>Locus tag{arrow('locusTag')}</button>
    <button onclick={() => sortBy('name')}>Gene{arrow('name')}</button>
    <button onclick={() => sortBy('product')}>Product (function){arrow('product')}</button>
    {#if hitInfo}<span class="hh" title="Best hit of the last database search ({hitInfo.name}). Click × to hide the column.">Hit in {hitInfo.name} <button class="x" onclick={clearHits} aria-label="Hide the hit column">×</button></span>{/if}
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
          class:hits={!!hitInfo}
          class:sel={r.id === app.selected}
          class:pick={pickSet.has(r.id)}
          class:inview={follow && inView(r)}
          style:top="{(first + i) * ROW_H}px"
          onclick={(e) => rowClick(e, r)}
          oncontextmenu={(e) => openFeatureMenu(e, r.id, 'list')}
          role="row"
          tabindex="-1"
          aria-selected={pickSet.has(r.id)}
          onkeydown={() => {}}
        >
          <span class="ck"><input type="checkbox" checked={pickSet.has(r.id)} onclick={(e) => tick(e, r)} aria-label="Select {r.locusTag || r.name}" tabindex="-1" /></span>
          {#if showContig}<span class="dim ell">{app.genome?.records[r.record]?.name}</span>{/if}
          <span class="ell mono lt"><i style:background={kindStyle(r.kind).fill}></i>{r.locusTag || r.name}</span>
          <span class="ell strong">{r.locusTag && r.name !== r.locusTag ? r.name : ''}</span>
          <span class="ell" class:dim={r.product === 'hypothetical protein'} title={r.product}>{r.product}{r.pseudo ? ' (pseudo)' : ''}</span>
          {#if hitInfo}{@const h = hitInfo.byId[r.id]}<span class="ell hit" title={h ? `${h.hit} ${h.description} (${h.identity.toFixed(1)}% identical)` : ''}>{#if h}<b>{h.identity.toFixed(0)}%</b> {h.hit} {h.description}{/if}</span>{/if}
          <span class="r num">{num(r.start + 1)}</span>
          <span class="r num">{num(r.end)}</span>
          <span class="c">{strandSymbol(r.strand)}</span>
          <span class="r num">{num(r.length)}</span>
          <span class="dim ell">{r.kind}</span>
        </div>
      {/each}
    </div>
    {#if rows.length && !filtered.length}
      <p class="none">{onlyPicked ? 'No selected gene among the listed ones: untick "Only selected" or choose All contigs.' : 'No feature matches the filter.'}</p>
    {/if}
  </div>
</section>
{#if listOpen}<SelectFromList onapply={selectNames} onclose={() => (listOpen = false)} />{/if}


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
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    padding: 8px 10px;
    border-bottom: 1px solid var(--line);
  }
  .toolbar input[type='search'] {
    width: 260px;
    flex: 0 1 260px;
    min-width: 150px;
  }
  .toolbar select {
    min-width: 110px;
    max-width: 220px;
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
    grid-template-columns: 26px minmax(110px, 150px) minmax(50px, 90px) minmax(160px, 1fr) 76px 76px 22px 64px minmax(60px, 90px);
    column-gap: 8px;
    align-items: center;
    padding: 0 12px;
  }
  .head.hits,
  .row.hits {
    grid-template-columns: 26px minmax(110px, 150px) minmax(50px, 90px) minmax(140px, 1fr) minmax(120px, 0.8fr) 76px 76px 22px 64px minmax(60px, 90px);
  }
  .head.multi.hits,
  .row.multi.hits {
    grid-template-columns: 26px minmax(80px, 140px) minmax(110px, 150px) minmax(50px, 90px) minmax(140px, 1fr) minmax(120px, 0.8fr) 76px 76px 22px 64px minmax(60px, 90px);
  }
  .hh { display: flex; align-items: center; gap: 4px; font-weight: 600; overflow: hidden; white-space: nowrap; }
  .hh .x { min-height: 0; padding: 0 5px; line-height: 1.2; }
  .hit { color: #0e7c7b; }
  :global([data-theme='dark']) .hit { color: #5fd0cc; }
  .head.multi,
  .row.multi {
    grid-template-columns: 26px minmax(80px, 140px) minmax(110px, 150px) minmax(50px, 90px) minmax(160px, 1fr) 76px 76px 22px 64px minmax(60px, 90px);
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
  .selbar button {
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
  }
  .ck {
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .ck input {
    margin: 0;
    width: 15px;
    height: 15px;
    cursor: pointer;
  }
  .tiphint {
    margin: 0;
    padding: 4px 10px;
    font-size: 12px;
    color: var(--ink-muted);
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
