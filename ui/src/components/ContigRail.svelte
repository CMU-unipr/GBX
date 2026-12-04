<script lang="ts">
  import { app, recordPlace, showRecord } from '../lib/store.svelte';
  import { bp, num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  let filter = $state('');
  let order = $state<'file' | 'length'>('file');

  const records = $derived.by(() => {
    const g = app.genome;
    if (!g) return [];
    const q = filter.trim().toLowerCase();
    let list = g.records.filter(
      (r) => !q || r.name.toLowerCase().includes(q) || r.definition.toLowerCase().includes(q) || r.accession.toLowerCase().includes(q),
    );
    if (order === 'length') list = [...list].sort((a, b) => b.length - a.length);
    return list;
  });
  const maxLen = $derived(Math.max(1, ...(app.genome?.records.map((r) => r.length) ?? [1])));

  function shortDef(def: string) {
    // "Testus syntheticus strain X plasmid p1, complete sequence" → "plasmid p1"
    const m = def.match(/\b(chromosome[^,]*|plasmid[^,]*|contig[^,]*|scaffold[^,]*)/i);
    return m ? m[1] : def;
  }
</script>

<aside class="rail" aria-label="Contigs in the file">
  <header>
    <h2>{app.genome?.records.length === 1 ? '1 sequence' : `${app.genome?.records.length ?? 0} sequences`} <HelpButton id="contigs" /></h2>
    <button class="sort" onclick={() => (order = order === 'file' ? 'length' : 'file')} title="Change the order">
      {order === 'file' ? 'File order' : 'By length'}
    </button>
  </header>
  {#if (app.genome?.records.length ?? 0) > 6}
    <input class="filter" type="search" placeholder="Filter contigs" bind:value={filter} aria-label="Filter contigs" />
  {/if}
  <ul>
    {#each records as r (r.index)}
      <li>
        <button
          class:active={r.index === app.record}
          onclick={() => {
            showRecord(r.index);
            recordPlace();
          }}
          title={r.definition || r.name}
        >
          <span class="name">
            {r.name}
            {#if r.circular}<span class="circ" title="Circular">○</span>{/if}
          </span>
          <span class="def">{shortDef(r.definition)}</span>
          <span class="bar"><span style:width="{Math.max(1.5, (r.length / maxLen) * 100)}%"></span></span>
          <span class="meta">{bp(r.length)} · {num(r.featureCount)} features{r.hasSequence ? '' : ' · no sequence'}</span>
        </button>
      </li>
    {/each}
  </ul>
</aside>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    min-height: 0;
    height: 100%;
    background: var(--panel);
    border-right: 1px solid var(--line);
  }
  header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    padding: 12px 12px 8px;
  }
  h2 {
    font-size: 13px;
    font-weight: 700;
    margin: 0;
  }
  .sort {
    font-size: 12px;
    color: var(--ink-muted);
    background: none;
    border: none;
    padding: 2px 4px;
    border-radius: 4px;
  }
  .sort:hover {
    color: var(--ink);
    background: var(--hover);
  }
  .filter {
    margin: 0 10px 8px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0 6px 10px;
    overflow-y: auto;
    flex: 1;
  }
  li button {
    display: grid;
    height: auto;
    width: 100%;
    gap: 3px;
    text-align: left;
    padding: 8px 8px 9px;
    border: none;
    border-radius: 7px;
    background: none;
    color: inherit;
  }
  li button:hover {
    background: var(--hover);
  }
  li button.active {
    background: var(--selected-bg);
    box-shadow: inset 3px 0 0 var(--accent);
  }
  .name {
    font-weight: 700;
    font-size: 12.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .circ {
    color: var(--ink-muted);
    font-weight: 400;
    margin-left: 2px;
  }
  .def {
    font-size: 12px;
    color: var(--ink-muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 4px;
    border-radius: 2px;
    background: var(--line);
    overflow: hidden;
    margin: 2px 0 1px;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    opacity: 0.75;
  }
  .meta {
    font-size: 11.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
</style>
