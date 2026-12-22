<script lang="ts">
  import { update, checkForUpdate, openLink, downloadUrl } from '../lib/update.svelte';
  import { onMount } from 'svelte';
  import { app, saveSettings, type Appearance, type Theme } from '../lib/store.svelte';
  import { CODES } from '../lib/seq';
  import { kindStyle } from '../lib/colors';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import { UI_SCALES, autoScale } from '../lib/ui-scale.svelte';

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
    const timer = setTimeout(() => window.addEventListener('mousedown', away), 0);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('mousedown', away);
    };
  });
</script>

<div class="settings" bind:this={panel} role="dialog" aria-label="Settings">
  <fieldset>
    <legend>Appearance <HelpButton id="appearance" /></legend>
    <div class="seg" role="group" aria-label="Appearance">
      {#each [['classic', 'Classic'], ['manga', 'Manga (fun mode)']] as [value, label] (value)}
        <button class:on={app.settings.appearance === value} aria-pressed={app.settings.appearance === value}
          onclick={() => { app.settings.appearance = value as Appearance; saveSettings(); }}>{label}</button>
      {/each}
    </div>
    <p class="note">{app.settings.appearance === 'manga'
      ? 'Manga mode only changes colours, pictures and jokes: every analysis, number and button works exactly as in Classic.'
      : 'Classic is the standard look. Manga is an optional fun mode with comic colours and jokes; the analyses are identical.'}</p>
    {#if app.settings.appearance === 'manga'}
      <label><input type="checkbox" bind:checked={app.settings.showArtwork} onchange={saveSettings} /> Show character illustrations</label>
      <label><input type="checkbox" bind:checked={app.settings.standBanter} onchange={saveSettings} /> Stand banter</label>
      {#if app.settings.standBanter}
        <label>Dialogue language
          <select bind:value={app.settings.standLanguage} onchange={saveSettings}><option value="it">Italiano</option><option value="en">English</option></select>
        </label>
      {/if}
    {/if}
  </fieldset>
  <fieldset>
    <legend>Interface size <HelpButton id="appearance" /></legend>
    <label>Size of text, buttons and plots
      <select value={app.settings.uiScale ?? 0} onchange={(e) => { app.settings.uiScale = Number(e.currentTarget.value); saveSettings(); }}>
        {#each UI_SCALES as [v, l] (v)}<option value={v}>{l}{v === 0 ? ` (now ${Math.round(autoScale() * 100)}%)` : ''}</option>{/each}
      </select>
    </label>
    <p class="note">Automatic enlarges the interface on 4K screens used at 100% system scaling. Choose a larger size if the text looks small on your monitor.</p>
  </fieldset>
  <fieldset>
    <legend>Updates <HelpButton id="getting-started" /></legend>
    <label><input type="checkbox" bind:checked={app.settings.checkUpdates} onchange={saveSettings} /> Check for a new version when GBX starts</label>
    <div class="updrow">
      <button onclick={() => void checkForUpdate(true)} disabled={update.checking}>{update.checking ? 'Checking…' : 'Check now'}</button>
      <span class="note">You have GBX {update.current}.</span>
    </div>
    {#if update.status}<p class="note" role="status">{update.status}</p>{/if}
    {#if update.latest && update.available}
      <div class="updrow">
        <button class="primary" onclick={() => void openLink(downloadUrl())}>Download GBX {update.latest}</button>
        <button onclick={() => void openLink(update.url)}>What's new</button>
      </div>
    {/if}
    <p class="note">GBX only asks GitHub for the number of the latest release, at most once a day; nothing about your files is sent. Install the new version over the old one: settings, recent files and projects are kept.</p>
  </fieldset>
  <fieldset>
    <legend>Theme</legend>
    <div class="seg">
      {#each [['system', 'System'], ['light', 'Light'], ['dark', 'Dark']] as [v, l] (v)}
        <button class:on={app.settings.theme === v} aria-pressed={app.settings.theme === v} onclick={() => setTheme(v as Theme)}>{l}</button>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend>View <HelpButton id="locus-view" /></legend>
    <label><input type="checkbox" bind:checked={app.settings.mergeGenes} onchange={saveSettings} /> Hide gene features already drawn as CDS or RNA</label>
    <label><input type="checkbox" bind:checked={app.settings.showGc} onchange={saveSettings} /> GC content plot</label>
    <label><input type="checkbox" bind:checked={app.settings.showFrames} onchange={saveSettings} /> Stop codons in the six frames</label>
    <label><input type="checkbox" bind:checked={app.settings.showSequence} onchange={saveSettings} /> Bases and amino acids when zoomed in</label>
    <label><input type="checkbox" bind:checked={app.settings.showSeqPane} onchange={saveSettings} /> Sequence pane under the view</label>
    <label><input type="checkbox" bind:checked={app.settings.seqStripAlways} disabled={!app.settings.showSeqPane} onchange={saveSettings} /> Keep it there also in a low window (otherwise it becomes a tab of the tables)</label>
  </fieldset>

  <fieldset>
    <legend>Gene labels <HelpButton id="features" /></legend>
    <div class="seg">
      {#each [['locus_tag', 'Locus tag'], ['gene', 'Gene name'], ['product', 'Product']] as [v, l] (v)}
        <button class:on={app.settings.labelBy === v} onclick={() => { app.settings.labelBy = v as 'locus_tag'; saveSettings(); }}>{l}</button>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend>Genetic code for the frames <HelpButton id="reading-frames" /></legend>
    <select bind:value={app.settings.geneticCode} onchange={saveSettings}>
      {#each CODES as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
    </select>
  </fieldset>

  {#if kinds.length}
    <fieldset>
      <legend>Feature types shown</legend>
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
    max-height: calc(calc(100 * var(--vh, 1vh)) - 90px);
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
  .note {
    margin: 2px 0 6px;
    font-size: 12px;
    line-height: 1.45;
    color: var(--ink-muted);
  }
  .updrow {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    margin: 4px 0;
  }
</style>
