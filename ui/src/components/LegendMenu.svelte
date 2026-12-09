<script lang="ts">
  import { layoutRect, viewport } from '../lib/ui-scale.svelte';
  // Colour legend of the feature types, as a small menu: it also lets the user
  // hide or show each type in the view.
  import { app, saveSettings } from '../lib/store.svelte';
  import { kindStyle } from '../lib/colors';
  import HelpButton from './HelpButton.svelte';

  let open = $state(false);
  let trigger = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  let left = $state(0);
  let top = $state(0);

  const kinds = $derived((app.genome?.kinds ?? []).filter(([k]) => k !== 'source' && !(k === 'gene' && app.settings.mergeGenes)));
  const shown = $derived(kinds.filter(([k]) => !app.settings.hiddenKinds.includes(k)));

  function place() {
    if (!trigger) return;
    const r = layoutRect(trigger);
    const w = 300;
    left = Math.max(12, Math.min(r.left, viewport().w - w - 12));
    top = r.bottom + 6;
  }
  function toggle(k: string) {
    const h = app.settings.hiddenKinds;
    app.settings.hiddenKinds = h.includes(k) ? h.filter((x) => x !== k) : [...h, k];
    saveSettings();
  }
  function outside(e: PointerEvent) {
    if (!open) return;
    const t = e.target as Node;
    if (menu?.contains(t) || trigger?.contains(t)) return;
    open = false;
  }
</script>

<svelte:window onpointerdown={outside} onkeydown={(e) => { if (open && e.key === 'Escape') open = false; }} />

<button bind:this={trigger} class="sm imgbtn chip" aria-expanded={open} onclick={() => { place(); open = !open; }} title="What the colours mean; hide or show each type of feature">
  <span class="sw">{#each shown.slice(0, 4) as [k] (k)}<i style:background={kindStyle(k).fill}></i>{/each}</span>
  Colours ▾
</button>
{#if open}
  <div bind:this={menu} class="legend-menu" role="group" aria-label="Feature colours" style:left={`${left}px`} style:top={`${top}px`}>
    <p class="lead">Feature colours <HelpButton id="features" /></p>
    {#each kinds as [k, n] (k)}
      <label>
        <input type="checkbox" checked={!app.settings.hiddenKinds.includes(k)} onchange={() => toggle(k)} />
        <i style:background={kindStyle(k).fill}></i>
        <span class="k">{k}</span>
        <span class="n">{n.toLocaleString('en-US')}</span>
      </label>
    {/each}
    <div class="row"><i class="pseudo"></i><span>striped = pseudogene (not functional)</span></div>
    <p class="hint">Untick a type to hide it from the view and the tables; the file is not changed.</p>
  </div>
{/if}

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .sw {
    display: inline-flex;
    gap: 2px;
  }
  .sw i,
  label i,
  .row i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
    display: inline-block;
    flex: none;
  }
  .legend-menu {
    position: fixed;
    z-index: 40;
    width: 300px;
    max-height: calc(70 * var(--vh, 1vh));
    overflow: auto;
    padding: 10px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgb(15 8 25 / 0.2);
    display: grid;
    gap: 6px;
    font-size: 13px;
    white-space: normal;
  }
  label,
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    cursor: pointer;
  }
  .k {
    flex: 1;
  }
  .n {
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .row .pseudo {
    border: 1px solid var(--ink-muted);
    background: repeating-linear-gradient(135deg, var(--ink-muted) 0 1.5px, transparent 1.5px 4px);
  }
  .lead {
    margin: 0;
    font-weight: 600;
  }
  .hint {
    margin: 2px 0 0;
    font-size: 12px;
    color: var(--ink-muted);
  }
</style>
