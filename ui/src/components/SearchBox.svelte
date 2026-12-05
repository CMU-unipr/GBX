<script lang="ts">
  import { call } from '../lib/api';
  import { app, focusFeature, goto, recordPlace, showRecord } from '../lib/store.svelte';
  import { kindStyle } from '../lib/colors';
  import { bp, num } from '../lib/format';
  import type { SearchHit } from '../lib/types';

  let input: HTMLInputElement;
  let query = $state('');
  let hits = $state<SearchHit[]>([]);
  let open = $state(false);
  let active = $state(-1);
  let timer: ReturnType<typeof setTimeout> | undefined;
  let seq = 0;
  /** query whose results are in `hits` */
  let hitsFor = '';
  let hitsGenome: number | undefined;

  export function focus() {
    input?.focus();
    input?.select();
  }

  const looksLikeCoords = $derived(/^([^\s:]+:)?[\d.,_ ]+(-|\.\.)[\d.,_ ]+$/.test(query.trim()) || /^[\d.,_]+$/.test(query.trim()));

  function onInput() {
    clearTimeout(timer);
    seq++;
    hitsFor = '';
    hits = [];
    active = -1;
    open = false;
    const q = query.trim();
    if (!q || !app.genome) return;
    timer = setTimeout(() => runSearch(q), 90);
  }

  async function runSearch(q: string): Promise<boolean> {
    const genomeId = app.genome?.id;
    if (genomeId === undefined || !q) return false;
    const my = ++seq;
    const current = () => my === seq && app.genome?.id === genomeId && query.trim() === q;
    try {
      const r = await call<SearchHit[]>('search', { genomeId, query: q, limit: 40 });
      if (!current()) return false;
      // a gene drawn by its CDS would appear twice: keep the CDS
      hits = app.settings.mergeGenes ? r.filter((h) => !(h.feature?.kind === 'gene' && h.feature.hasChild)) : r;
      hitsFor = q;
      hitsGenome = genomeId;
      active = hits.length ? 0 : -1;
      open = true;
      return true;
    } catch {
      if (current()) hits = [];
      return false;
    }
  }

  function choose(h: SearchHit) {
    open = false;
    if (hitsGenome !== app.genome?.id || hitsFor !== query.trim()) return;
    if (h.feature) focusFeature(h.feature);
    else showRecord(h.record);
    recordPlace();
    input.blur();
  }

  async function onKey(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      open = true;
      active = Math.min(hits.length - 1, active + 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      active = Math.max(0, active - 1);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      clearTimeout(timer);
      // Enter pressed before the results arrived: search now, then choose
      const q = query.trim();
      const genomeId = app.genome?.id;
      if (!q || genomeId === undefined) return;
      if (!looksLikeCoords && (hitsFor !== q || hitsGenome !== genomeId)) {
        const found = await runSearch(q);
        if (!found || query.trim() !== q || app.genome?.id !== genomeId) return;
      }
      seq++;
      if (looksLikeCoords || active < 0 || !hits[active]) {
        open = false;
        if (await goto(query)) {
          recordPlace();
          input.blur();
        }
      } else {
        choose(hits[active]);
      }
    } else if (e.key === 'Escape') {
      clearTimeout(timer);
      seq++;
      open = false;
      input.blur();
    }
  }
</script>

<div class="search" data-tour="search">
  <svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.6" /><path d="M10.5 10.5 14 14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
  <input
    bind:this={input}
    bind:value={query}
    oninput={onInput}
    onkeydown={onKey}
    onfocus={() => hits.length && hitsGenome === app.genome?.id && (open = true)}
    onblur={() => setTimeout(() => (open = false), 150)}
    type="search"
    placeholder={(app.genome?.records.length ?? 0) > 1 ? `Search all ${app.genome?.records.length} contigs: gene, locus_tag, product, or contig:1000-2000` : 'Search gene, locus_tag, product, or a position like 1000-2000'}
    aria-label="Search or go to a position"
    autocomplete="off"
    spellcheck="false"
    disabled={!app.genome}
  />
  <kbd>/</kbd>
  {#if open && query.trim()}
    <div class="results" role="listbox">
      {#if looksLikeCoords}
        <div class="hint">Press Enter to go to the position</div>
      {:else}
        {@const nrec = new Set(hits.map((h) => h.record)).size}
        <div class="hint">
          {hits.length ? `${hits.length >= 40 ? 'First 40' : hits.length} result${hits.length === 1 ? '' : 's'}` : 'No result'}{(app.genome?.records.length ?? 0) > 1 ? ` · searched all ${app.genome?.records.length} contigs${hits.length ? `, found in ${nrec}` : ''}` : ''}
        </div>
      {/if}
      {#each hits as h, i (i)}
        <button
          class="hit"
          class:active={i === active}
          role="option"
          aria-selected={i === active}
          onmousedown={(e) => {
            e.preventDefault();
            choose(h);
          }}
          onmouseenter={() => (active = i)}
        >
          {#if h.feature}
            <span class="sw" style:background={kindStyle(h.feature.kind).fill}></span>
            <span class="main">
              <span class="nm">{h.feature.name}</span>
              <span class="sub">
                {h.feature.kind}{#if h.feature.locusTag && h.feature.locusTag !== h.feature.name} · {h.feature.locusTag}{/if}{#if h.field !== 'gene' && h.field !== 'locus_tag' && h.field !== 'Name'} · {h.field}: {h.text}{:else if h.feature.product} · {h.feature.product}{/if}
              </span>
            </span>
            <span class="where">{h.recordName}<br />{num(h.feature.start + 1)}</span>
          {:else}
            <span class="sw rec"></span>
            <span class="main"><span class="nm">{h.recordName}</span><span class="sub">whole sequence</span></span>
            <span class="where">{bp(h.recordLength)}</span>
          {/if}
        </button>
      {:else}
        {#if !looksLikeCoords}<div class="hint">Nessun risultato</div>{/if}
      {/each}
    </div>
  {/if}
</div>

<style>
  .search {
    position: relative;
    flex: 1;
    max-width: 620px;
    min-width: 170px;
  }
  .icon {
    position: absolute;
    left: 10px;
    top: 50%;
    width: 15px;
    height: 15px;
    transform: translateY(-50%);
    color: var(--ink-muted);
    pointer-events: none;
  }
  input {
    width: 100%;
    padding-left: 32px;
    padding-right: 34px;
    height: 34px;
  }
  kbd {
    position: absolute;
    right: 9px;
    top: 50%;
    transform: translateY(-50%);
    font-size: 11.5px;
    color: var(--ink-muted);
    border: 1px solid var(--line);
    border-radius: 4px;
    padding: 0 5px;
    pointer-events: none;
  }
  .results {
    position: absolute;
    z-index: 20;
    top: calc(100% + 6px);
    left: 0;
    right: 0;
    max-height: min(480px, 70vh);
    overflow-y: auto;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 9px;
    box-shadow: 0 14px 40px rgb(10 20 30 / 0.18);
    padding: 5px;
  }
  .hint {
    padding: 8px 10px;
    color: var(--ink-muted);
    font-size: 12.5px;
  }
  .hit {
    height: auto;
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    text-align: left;
    padding: 7px 9px;
    border: none;
    border-radius: 6px;
    background: none;
    color: inherit;
  }
  .hit.active {
    background: var(--selected-bg);
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    flex: none;
  }
  .sw.rec {
    background: var(--ink-muted);
    border-radius: 50%;
  }
  .main {
    display: grid;
    min-width: 0;
    flex: 1;
  }
  .nm {
    font-weight: 700;
    font-size: 13px;
  }
  .sub,
  .nm {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .sub {
    font-size: 12px;
    color: var(--ink-muted);
  }
  .where {
    font-size: 11.5px;
    color: var(--ink-muted);
    text-align: right;
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
</style>
