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

  export function focus() {
    input?.focus();
    input?.select();
  }

  const looksLikeCoords = $derived(/^([^\s:]+:)?[\d.,_ ]+(-|\.\.)[\d.,_ ]+$/.test(query.trim()) || /^[\d.,_]+$/.test(query.trim()));

  function onInput() {
    clearTimeout(timer);
    const q = query.trim();
    if (!q || !app.genome) {
      hits = [];
      open = false;
      return;
    }
    timer = setTimeout(async () => {
      const my = ++seq;
      try {
        const r = await call<SearchHit[]>('search', { genomeId: app.genome!.id, query: q, limit: 40 });
        if (my !== seq) return;
        // a gene drawn by its CDS would appear twice: keep the CDS
        hits = app.settings.mergeGenes ? r.filter((h) => !(h.feature?.kind === 'gene' && h.feature.hasChild)) : r;
        active = hits.length ? 0 : -1;
        open = true;
      } catch {
        hits = [];
      }
    }, 90);
  }

  function choose(h: SearchHit) {
    open = false;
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
      open = false;
      input.blur();
    }
  }
</script>

<div class="search">
  <svg class="icon" viewBox="0 0 16 16" aria-hidden="true"><circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.6" /><path d="M10.5 10.5 14 14" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
  <input
    bind:this={input}
    bind:value={query}
    oninput={onInput}
    onkeydown={onKey}
    onfocus={() => hits.length && (open = true)}
    onblur={() => setTimeout(() => (open = false), 150)}
    type="search"
    placeholder="Cerca gene, locus_tag, prodotto, oppure contig:1000-2000"
    aria-label="Cerca o vai a una posizione"
    autocomplete="off"
    spellcheck="false"
    disabled={!app.genome}
  />
  <kbd>/</kbd>
  {#if open && query.trim()}
    <div class="results" role="listbox">
      {#if looksLikeCoords}
        <div class="hint">Premi Invio per andare alla posizione</div>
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
                {#if h.field !== 'gene' && h.field !== 'locus_tag' && h.field !== 'Name'}{h.field}: {h.text}{:else}{h.feature.kind}{/if}
              </span>
            </span>
            <span class="where">{h.recordName}<br />{num(h.feature.start + 1)}</span>
          {:else}
            <span class="sw rec"></span>
            <span class="main"><span class="nm">{h.recordName}</span><span class="sub">sequenza intera</span></span>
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
    min-width: 200px;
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
    font-size: 11px;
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
