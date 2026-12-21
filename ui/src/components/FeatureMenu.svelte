<script lang="ts">
  import { unzoom, viewport } from '../lib/ui-scale.svelte';
  // Right-click menu of the selected features: FASTA (nucleotides or proteins), details.
  import { app, focusFeature, recordPlace } from '../lib/store.svelte';
  import { featureMenu, picks, saveFasta, copyFasta, clearPicks, saveTable, togglePick, geneTools } from '../lib/selection.svelte';
  import { tick } from 'svelte';
  import { searchSimilar } from '../lib/homology.svelte';

  import { listHooks } from '../lib/selection.svelte';
  const onselectall = () => listHooks.selectAll?.();
  let el = $state<HTMLDivElement>();
  let pos = $state({ left: 0, top: 0 });
  let label = $state('');

  $effect(() => {
    if (!featureMenu.open) return;
    void place();
  });
  async function place() {
    await tick();
    const w = el?.offsetWidth ?? 260, h = el?.offsetHeight ?? 280;
    const vp = viewport();
    pos = { left: Math.max(4, Math.min(unzoom(featureMenu.x), vp.w - w - 8)), top: Math.max(4, Math.min(unzoom(featureMenu.y), vp.h - h - 8)) };
    el?.querySelector('button')?.focus();
  }
  $effect(() => {
    const ids = featureMenu.ids;
    if (!featureMenu.open || ids.length !== 1 || !app.genome) return;
    label = '';
    import('../lib/api').then(({ call }) => call<{ feature: { name: string; locusTag?: string | null; product?: string | null } }>('get_feature', { genomeId: app.genome!.id, featureId: ids[0] })).then((d) => {
      label = [d.feature.name, d.feature.product].filter(Boolean).join(' · ');
    }).catch(() => {});
  });
  function close() {
    featureMenu.open = false;
  }
  function act(f: () => unknown) {
    close();
    void f();
  }
  function outside(e: PointerEvent) {
    if (featureMenu.open && el && !el.contains(e.target as Node)) close();
  }
  async function details() {
    const id = featureMenu.ids[0];
    const r = await import('../lib/api').then(({ call }) => call<{ feature: { id: number; record: number; start: number; end: number } }>('get_feature', { genomeId: app.genome!.id, featureId: id }));
    focusFeature(r.feature);
    recordPlace();
    app.detailOpen = true;
  }
  const ids = $derived(featureMenu.ids);
  const n = $derived(ids.length);
  const picked = $derived(n === 1 && picks.ids.includes(ids[0]));
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => { if (featureMenu.open && e.key === 'Escape') { e.preventDefault(); close(); } }} onblur={close} />

{#if featureMenu.open && n}
  <div bind:this={el} class="fmenu" role="menu" aria-label="Selected features" style:left="{pos.left}px" style:top="{pos.top}px">
    <p class="title">{n === 1 ? label || '1 feature' : `${n} selected features`}</p>
    <button role="menuitem" onclick={() => act(() => saveFasta(ids, 'dna'))}>Save nucleotide FASTA…</button>
    <button role="menuitem" onclick={() => act(() => saveFasta(ids, 'protein'))}>Save protein FASTA…</button>
    <button role="menuitem" onclick={() => act(() => copyFasta(ids, 'dna'))}>Copy nucleotide FASTA</button>
    <button role="menuitem" onclick={() => act(() => copyFasta(ids, 'protein'))}>Copy protein FASTA</button>
    <button role="menuitem" onclick={() => act(() => saveTable(ids, 'xlsx'))}>Save table (Excel)…</button>
    <button role="menuitem" onclick={() => act(() => saveTable(ids, 'csv'))}>Save table (CSV)…</button>
    <button role="menuitem" onclick={() => act(() => searchSimilar(ids, 'protein', n === 1 ? label.split(' · ')[0] : ''))}>Find similar proteins (BLAST-like)…</button>
    <button role="menuitem" onclick={() => act(() => searchSimilar(ids, 'dna', n === 1 ? label.split(' · ')[0] : ''))}>Find similar DNA (BLAST-like)…</button>
    <button role="menuitem" onclick={() => act(() => (geneTools.primers = [...ids]))}>Design qPCR primers{n > 1 ? ` for ${n} genes` : ''}…</button>
    <hr />
    {#if n === 1}
      <button role="menuitem" onclick={() => act(details)}>Show details, sequence and qPCR primers</button>
      {#if picked}
        <button role="menuitem" onclick={() => act(() => togglePick(ids[0]))}>Remove from the selection</button>
      {:else}
        <button role="menuitem" onclick={() => act(() => togglePick(ids[0]))}>Add to the selection{picks.ids.length ? ` (${picks.ids.length} selected)` : ''}</button>
      {/if}
    {/if}
    {#if listHooks.selectAll && featureMenu.source === 'list'}<button role="menuitem" onclick={() => act(onselectall)}>Select all listed features</button>{/if}
    {#if picks.ids.length}<button role="menuitem" onclick={() => act(clearPicks)}>Clear the selection ({picks.ids.length})</button>{/if}
    <p class="hint">Proteins are written only for CDS; nucleotides follow the gene's strand (reverse-complemented for − strand genes, introns and joins handled).</p>
  </div>
{/if}

<style>
  .fmenu {
    position: fixed;
    z-index: 95;
    min-width: 250px;
    max-width: 330px;
    padding: 6px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.28);
    display: grid;
    gap: 2px;
    font-size: 13px;
  }
  .fmenu button {
    text-align: left;
    border: none;
    background: none;
    height: 30px;
    padding: 0 10px;
    border-radius: 6px;
  }
  .fmenu button:hover,
  .fmenu button:focus-visible {
    background: var(--hover-bg, var(--panel));
  }
  .title {
    margin: 2px 10px 6px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hint {
    margin: 4px 10px 2px;
    font-size: 11.5px;
    color: var(--ink-muted);
    line-height: 1.35;
  }
  hr {
    border: none;
    border-top: 1px solid var(--line);
    margin: 4px 0;
  }
</style>
