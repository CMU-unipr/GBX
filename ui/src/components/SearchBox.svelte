<script lang="ts">
  import { call } from '../lib/api';
  import { app, focusFeature, goto, recordPlace, selectRegion, showRecord } from '../lib/store.svelte';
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

  const looksLikeCoords = $derived(/^([^\s:]+:)?[\d.,_ ]+(-|\.\.)[\d.,_ ]+$/.test(query.trim()) || /^([^\s:]+:)?[\d.,_]+$/.test(query.trim()));
  /** a DNA sequence (IUPAC letters, at least 8, mostly A/C/G/T): searched on both strands */
  function isDna(q: string) {
    const t = q.replace(/\s+/g, '');
    return t.length >= 8 && /^[ACGTUNRYSWKMBDHV]+$/i.test(t) && (t.match(/[ACGTU]/gi)?.length ?? 0) >= t.length * 0.7;
  }
  type SeqHit = { record: number; start: number; end: number; strand: number; seq: string; mismatches: number; context: string };
  let seqHits = $state<SeqHit[]>([]);
  let seqTotal = $state(0);
  let seqMm = $state(0);
  const allCount = $derived(hits.length + seqHits.length);

  function onInput() {
    clearTimeout(timer);
    seq++;
    hitsFor = '';
    hits = [];
    seqHits = [];
    seqTotal = 0;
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
      const dna = isDna(q);
      const [r, m] = await Promise.all([
        call<SearchHit[]>('search', { genomeId, query: q, limit: 40 }),
        dna ? call<{ hits: SeqHit[]; total: number }>('motif_search', { genomeId, pattern: q.replace(/\s+/g, '').toUpperCase().replace(/U/g, 'T'), mismatches: 0, limit: 200 }) : Promise.resolve(null),
      ]);
      if (!current()) return false;
      let mm = 0;
      let sres = m;
      // no exact match of a long sequence (e.g. a primer): allow one mismatch
      if (dna && sres && !sres.total && q.replace(/\s+/g, '').length >= 15) {
        sres = await call<{ hits: SeqHit[]; total: number }>('motif_search', { genomeId, pattern: q.replace(/\s+/g, '').toUpperCase().replace(/U/g, 'T'), mismatches: 1, limit: 200 });
        mm = 1;
        if (!current()) return false;
      }
      seqHits = sres?.hits.slice(0, 30) ?? [];
      seqTotal = sres?.total ?? 0;
      seqMm = mm;
      // a gene drawn by its CDS would appear twice: keep the CDS
      hits = app.settings.mergeGenes ? r.filter((h) => !(h.feature?.kind === 'gene' && h.feature.hasChild)) : r;
      hitsFor = q;
      hitsGenome = genomeId;
      active = hits.length + seqHits.length ? 0 : -1;
      open = true;
      return true;
    } catch {
      if (current()) hits = [];
      return false;
    }
  }

  function chooseSeq(h: SeqHit) {
    open = false;
    const pad = Math.max(150, (h.end - h.start) * 3);
    showRecord(h.record, Math.max(0, h.start - pad), h.end + pad);
    selectRegion(h.start, h.end, { strand: h.strand });
    recordPlace();
    input.blur();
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
      active = Math.min(allCount - 1, active + 1);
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
      if (!looksLikeCoords && active >= hits.length && seqHits[active - hits.length]) {
        chooseSeq(seqHits[active - hits.length]);
      } else if (looksLikeCoords || active < 0 || !hits[active]) {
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
    placeholder={(app.genome?.records.length ?? 0) > 1 ? `Search ${app.genome?.records.length} contigs: gene, product, contig:1000-2000 or a DNA sequence` : 'Search gene, product, a position like 1000-2000, or a DNA sequence'}
    aria-label="Search a gene or product, go to a position, or find a DNA sequence"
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
          {hits.length ? `${hits.length >= 40 ? 'First 40' : hits.length} result${hits.length === 1 ? '' : 's'}` : seqHits.length ? 'No feature with this name' : 'No result'}{(app.genome?.records.length ?? 0) > 1 ? ` · searched all ${app.genome?.records.length} contigs${hits.length ? `, found in ${nrec}` : ''}` : ''}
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
      {/each}
      {#if !looksLikeCoords && isDna(query)}
        <div class="hint seqhead">
          DNA sequence: {seqTotal ? `${num(seqTotal)} ${seqMm ? 'match with at most 1 mismatch' : 'exact match'}${seqTotal === 1 ? '' : 'es'} on both strands${seqTotal > seqHits.length ? `, first ${seqHits.length} shown` : ''}` : 'not found on either strand (exact, or with 1 mismatch for 15+ bases)'}
        </div>
        {#each seqHits as h, k (k)}
          {@const i = hits.length + k}
          <button class="hit" class:active={i === active} role="option" aria-selected={i === active}
            onmousedown={(e) => { e.preventDefault(); chooseSeq(h); }} onmouseenter={() => (active = i)}>
            <span class="sw rec"></span>
            <span class="main"><span class="nm">{h.strand > 0 ? '+' : '−'} strand{h.mismatches ? ` · ${h.mismatches} mismatch` : ''}</span><span class="sub">{h.context}</span></span>
            <span class="where">{app.genome?.records[h.record]?.name}<br />{num(h.start + 1)}–{num(h.end)}</span>
          </button>
        {/each}
      {/if}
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
    max-height: min(480px, calc(70 * var(--vh, 1vh)));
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
