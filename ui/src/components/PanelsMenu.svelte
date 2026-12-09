<script lang="ts">
  import { layoutRect, viewport } from '../lib/ui-scale.svelte';
  // One menu for the panels around the genome view, so the top bar fits on one row.
  import { app, saveSettings } from '../lib/store.svelte';

  let { focus, onfocus, seqInDock, onpreset }: { focus: boolean; onfocus: () => void; seqInDock: boolean; onpreset: (p: 'genome' | 'balanced' | 'analysis') => void } = $props();

  let open = $state(false);
  let trigger = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  let left = $state(0);
  let top = $state(0);

  function place() {
    if (!trigger) return;
    const r = layoutRect(trigger);
    const w = Math.min(320, viewport().w - 24);
    left = Math.max(12, Math.min(r.right - w, viewport().w - w - 12));
    top = r.bottom + 8;
  }
  function outside(e: PointerEvent) {
    if (!open) return;
    const t = e.target as Node;
    if (menu?.contains(t) || trigger?.contains(t)) return;
    open = false;
  }
  const shown = $derived([app.railOpen, app.settings.showSeqPane, app.tableOpen, app.detailOpen].filter(Boolean).length);
</script>

<svelte:window onpointerdown={outside} onresize={() => open && place()} onkeydown={(e) => { if (open && e.key === 'Escape') { open = false; trigger?.focus(); } }} />

<button bind:this={trigger} data-tour="panels" class="toggle" class:on={focus} aria-expanded={open} aria-haspopup="true" onclick={() => { place(); open = !open; }} title="Show or hide the panels around the genome view">
  {focus ? 'Panels: focus' : `Panels ▾`}
</button>
{#if open}
  <div bind:this={menu} class="panels" role="group" aria-label="Panels" style:left={`${left}px`} style:top={`${top}px`}>
    <p class="lead">Quick layouts</p>
    <div class="presets">
      <button onclick={() => { onpreset('genome'); open = false; }} disabled={focus} title="Hide the sidebar and reduce the tables to their tabs: the genome view and its tracks get almost all the space">Genome first</button>
      <button onclick={() => { onpreset('balanced'); open = false; }} disabled={focus} title="Every panel open with the default sizes">Balanced</button>
      <button onclick={() => { onpreset('analysis'); open = false; }} disabled={focus} title="Large tables and plots, smaller genome view: for differential expression, QC and the other analyses">Tables first</button>
    </div>
    <hr />
    <label><input type="checkbox" bind:checked={app.railOpen} disabled={focus} /> <span><b>Sidebar</b> (left): contigs and RNA-seq samples</span></label>
    <label><input type="checkbox" checked={app.settings.showSeqPane} disabled={focus} onchange={() => { app.settings.showSeqPane = !app.settings.showSeqPane; saveSettings(); }} />
      <span><b>Sequence</b>: bases and six-frame translation{seqInDock && app.tableOpen ? ' — shown as the first tab of the tables, because the window is not tall enough for a separate strip' : ' under the view'}</span></label>
    <label><input type="checkbox" bind:checked={app.tableOpen} disabled={focus} /> <span><b>Tables and analyses</b> (bottom)</span></label>
    <label><input type="checkbox" bind:checked={app.detailOpen} disabled={focus} /> <span><b>Details</b> (right): the selected gene or region</span></label>
    <hr />
    <button class:primary={!focus} onclick={() => { onfocus(); open = false; }}>{focus ? 'Restore the panels' : 'Focus: genome view only'}</button>
    <p>{focus ? 'Focus hides every panel to give all the space to the genome.' : `${shown} of 4 panels shown. On a small screen, hide the ones you do not need: the genome view gets the space.`}</p>
  </div>
{/if}

<style>
  .panels {
    position: fixed;
    z-index: 40;
    width: min(320px, calc(calc(100 * var(--vw, 1vw)) - 24px));
    padding: 10px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgb(15 8 25 / 0.2);
    display: grid;
    gap: 8px;
    font-size: 13px;
    white-space: normal;
  }
  label {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    line-height: 1.35;
    cursor: pointer;
  }
  label input {
    margin-top: 2px;
  }
  hr {
    border: none;
    border-top: 1px solid var(--line);
    margin: 2px 0;
    width: 100%;
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 6px;
  }
  .presets button {
    padding: 0 6px;
    font-size: 12.5px;
  }
  p.lead {
    color: var(--ink);
    font-weight: 600;
    font-size: 12.5px;
  }
  p {
    margin: 0;
    color: var(--ink-muted);
    font-size: 12px;
  }
</style>
