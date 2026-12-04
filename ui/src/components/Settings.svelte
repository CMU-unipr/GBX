<script lang="ts">
  import { onMount } from 'svelte';
  import { app, saveSettings, type Theme } from '../lib/store.svelte';
  import { CODES } from '../lib/seq';
  import { kindStyle } from '../lib/colors';
  import { num } from '../lib/format';

  let { onclose }: { onclose: () => void } = $props();
  let panel: HTMLDivElement;

  const kinds = $derived(app.genome?.kinds ?? []);

  function toggleKind(k: string) {
    const h = app.settings.hiddenKinds;
    app.settings.hiddenKinds = h.includes(k) ? h.filter((x) => x !== k) : [...h, k];
    saveSettings();
  }

  function setTheme(t: Theme) {
    app.settings.theme = t;
    saveSettings();
  }

  onMount(() => {
    const away = (e: MouseEvent) => {
      if (panel && !panel.contains(e.target as Node) && !(e.target as HTMLElement).closest('.settings-wrap')) onclose();
    };
    setTimeout(() => window.addEventListener('mousedown', away), 0);
    return () => window.removeEventListener('mousedown', away);
  });
</script>

<div class="settings" bind:this={panel} role="dialog" aria-label="Impostazioni">
  <fieldset>
    <legend>Tema</legend>
    <div class="seg">
      {#each [['system', 'Sistema'], ['light', 'Chiaro'], ['dark', 'Scuro']] as [v, l] (v)}
        <button class:on={app.settings.theme === v} onclick={() => setTheme(v as Theme)}>{l}</button>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend>Vista</legend>
    <label><input type="checkbox" bind:checked={app.settings.mergeGenes} onchange={saveSettings} /> Nascondi i gene già rappresentati da CDS o RNA</label>
    <label><input type="checkbox" bind:checked={app.settings.showGc} onchange={saveSettings} /> Grafico del contenuto GC</label>
    <label><input type="checkbox" bind:checked={app.settings.showFrames} onchange={saveSettings} /> Codoni di stop nei 6 frame</label>
    <label><input type="checkbox" bind:checked={app.settings.showSequence} onchange={saveSettings} /> Sequenza alle basi</label>
  </fieldset>

  <fieldset>
    <legend>Codice genetico per i frame</legend>
    <select bind:value={app.settings.geneticCode} onchange={saveSettings}>
      {#each CODES as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
    </select>
  </fieldset>

  {#if kinds.length}
    <fieldset>
      <legend>Tipi di feature mostrati</legend>
      <div class="kinds">
        {#each kinds as [k, n] (k)}
          <label>
            <input type="checkbox" checked={!app.settings.hiddenKinds.includes(k)} onchange={() => toggleKind(k)} />
            <i style:background={kindStyle(k).fill}></i>
            {k} <span class="n">{num(n)}</span>
          </label>
        {/each}
      </div>
    </fieldset>
  {/if}
</div>

<style>
  .settings {
    position: absolute;
    right: 0;
    top: calc(100% + 8px);
    width: 330px;
    max-height: calc(100vh - 90px);
    overflow-y: auto;
    padding: 6px 14px 14px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 14px 40px rgb(10 20 30 / 0.2);
    z-index: 40;
  }
  fieldset {
    border: none;
    padding: 0;
    margin: 12px 0 0;
    display: grid;
    gap: 7px;
  }
  legend {
    font-weight: 700;
    font-size: 12.5px;
    margin-bottom: 6px;
    padding: 0;
  }
  label {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    line-height: 1.3;
  }
  .seg {
    display: flex;
    gap: 0;
    border: 1px solid var(--line);
    border-radius: 7px;
    overflow: hidden;
  }
  .seg button {
    flex: 1;
    border: none;
    border-radius: 0;
    background: none;
  }
  .seg button.on {
    background: var(--selected-bg);
    color: var(--ink);
    font-weight: 700;
  }
  .kinds {
    display: grid;
    gap: 6px;
  }
  .kinds i {
    width: 9px;
    height: 9px;
    border-radius: 2px;
  }
  .n {
    margin-left: auto;
    color: var(--ink-muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }
</style>
