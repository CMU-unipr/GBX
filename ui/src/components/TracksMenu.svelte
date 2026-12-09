<script lang="ts">
  // Show or hide the elements of the locus view.
  import { onMount } from 'svelte';
  import { app, saveSettings } from '../lib/store.svelte';
  import { rna, conditionColor } from '../lib/samples.svelte';
  import { TRACK_PRESETS, presetConfig, type TrackPreset, type TrackViewConfig } from '../lib/track-presets';
  import HelpButton from './HelpButton.svelte';
  import { tracks, chooseTracks, removeTrack } from '../lib/tracks.svelte';

  let { onclose }: { onclose: () => void } = $props();
  let panel: HTMLDivElement;
  const done = $derived(rna.samples.filter((s) => s.status === 'done'));
  const st = $derived(app.settings);

  function setViewConfig(config: TrackViewConfig) {
    const { groupTracks, ...settings } = config;
    Object.assign(app.settings, settings);
    rna.groupTracks = groupTracks;
    saveSettings();
  }

  function applyPreset(preset: TrackPreset) {
    const { showGc, showGcSkew, showGcFrame, showFrames, showSequence, showSeqPane, showPredictions } = app.settings;
    app.previousTrackView = { showGc, showGcSkew, showGcFrame, showFrames, showSequence, showSeqPane, showPredictions, groupTracks: rna.groupTracks };
    setViewConfig(presetConfig(preset));
  }

  function undoPreset() {
    if (!app.previousTrackView) return;
    setViewConfig(app.previousTrackView);
    app.previousTrackView = null;
  }

  function toggleSample(id: number) {
    rna.hiddenSamples = rna.hiddenSamples.includes(id) ? rna.hiddenSamples.filter((x) => x !== id) : [...rna.hiddenSamples, id];
  }
  function onlyCondition(c: string | null) {
    rna.hiddenSamples = c === null ? [] : done.filter((s) => s.condition !== c).map((s) => s.id);
  }
  function toggleTrack(id: number) {
    tracks.hidden = tracks.hidden.includes(id) ? tracks.hidden.filter((x) => x !== id) : [...tracks.hidden, id];
  }
  const KIND = { intervals: 'regions', signal: 'values', variants: 'variants' };
  const conds = $derived([...new Set(done.map((s) => s.condition))]);

  onMount(() => {
    const away = (e: MouseEvent) => {
      if (panel && !panel.contains(e.target as Node) && !(e.target as HTMLElement).closest('.tracks-wrap')) onclose();
    };
    const timer = setTimeout(() => window.addEventListener('mousedown', away), 0);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('mousedown', away);
    };
  });
</script>

<div class="menu" bind:this={panel} role="dialog" aria-label="Tracks shown in the view">
  <section>
    <h4>Track presets</h4>
    <div class="presets">
      {#each TRACK_PRESETS as preset (preset.id)}
        <button onclick={() => applyPreset(preset.id)} title={preset.description}>{preset.label}</button>
      {/each}
      {#if app.previousTrackView}<button class="link" onclick={undoPreset}>Undo preset</button>{/if}
    </div>
  </section>
  <section>
    <h4>Sequence analysis <HelpButton id="gc-content" /></h4>
    <label><input type="checkbox" bind:checked={app.settings.showGc} onchange={saveSettings} /> GC content</label>
    <label><input type="checkbox" bind:checked={app.settings.showGcSkew} onchange={saveSettings} /> GC skew</label>
    <label title="GC at the third codon position in the three forward frames (below 250 kb)"><input type="checkbox" bind:checked={app.settings.showGcFrame} onchange={saveSettings} /> GC frame plot</label>
  </section>
  <section>
    <h4>Genes and sequence <HelpButton id="reading-frames" /></h4>
    <label><input type="checkbox" bind:checked={app.settings.showFrames} onchange={saveSettings} /> Reading frames (stop codons, translation)</label>
    <label><input type="checkbox" bind:checked={app.settings.showSequence} onchange={saveSettings} /> Bases when zoomed in</label>
    <label><input type="checkbox" bind:checked={app.settings.showSeqPane} onchange={saveSettings} /> Sequence pane under the view</label>
    <label><input type="checkbox" bind:checked={app.settings.mergeGenes} onchange={saveSettings} /> Hide gene features drawn as CDS/RNA</label>
    <label title="Computed in the Operons &amp; regulation tab"><input type="checkbox" bind:checked={app.settings.showPredictions} onchange={saveSettings} /> Predicted operons, promoters, RBS, terminators</label>
    <div class="seg" role="group" aria-label="Gene labels">
      <span>Labels</span>
      {#each [['locus_tag', 'Locus tag'], ['gene', 'Gene'], ['product', 'Product']] as [v, l] (v)}
        <button class:on={st.labelBy === v} onclick={() => { app.settings.labelBy = v as 'locus_tag'; saveSettings(); }}>{l}</button>
      {/each}
    </div>
  </section>
  <section>
    <h4>RNA-seq <HelpButton id="coverage" /></h4>
    {#if done.length}
      <label title="Fold the coverage tracks into one header row under the genes, to give the space to the genome; click the header row in the view to show them again"><input type="checkbox" checked={!rna.covCollapsed} onchange={(e) => (rna.covCollapsed = !(e.target as HTMLInputElement).checked)} /> Show the coverage tracks</label>
      <label><input type="checkbox" bind:checked={rna.groupTracks} /> One track per condition (mean)</label>
      <label><input type="checkbox" checked={rna.scale === 'log'} onchange={(e) => (rna.scale = (e.target as HTMLInputElement).checked ? 'log' : 'linear')} /> Logarithmic scale</label>
      <label><input type="checkbox" bind:checked={rna.normalize} onchange={() => rna.version++} /> Normalise per million reads</label>
      {#if rna.novel}<label><input type="checkbox" bind:checked={rna.showNovel} /> Mark unannotated transcripts</label>{/if}
      <div class="samples">
        <div class="quick">
          Show:
          <button class="link" onclick={() => onlyCondition(null)}>all</button>
          {#each conds as c (c)}<button class="link" onclick={() => onlyCondition(c)}>only {c}</button>{/each}
        </div>
        {#each done as s (s.id)}
          <label>
            <input type="checkbox" checked={!rna.hiddenSamples.includes(s.id)} onchange={() => toggleSample(s.id)} />
            <i style:background={conditionColor(s.condition)}></i>{s.name} <span class="dim">{s.condition}</span>
          </label>
        {/each}
      </div>
    {:else}
      <p class="dim">Add BAM files in the Samples tab to show coverage tracks.</p>
    {/if}
  </section>
  <section>
    <h4>Your tracks (BED, bedGraph, WIG, VCF) <HelpButton id="user-tracks" /></h4>
    {#each tracks.list as t (t.id)}
      <div class="trk">
        <label title={t.path}><input type="checkbox" checked={!tracks.hidden.includes(t.id)} onchange={() => toggleTrack(t.id)} /> <span class="tn">{t.name}</span></label>
        <span class="dim nw">{t.count.toLocaleString('en-US')} {KIND[t.kind]}</span>
        <button class="link" onclick={() => removeTrack(t.id)} aria-label={`Remove ${t.name}`} title="Remove this track">remove</button>
      </div>
      {#if t.unmatched.length}<p class="dim warn">Sequence names not in this genome: {t.unmatched.slice(0, 4).join(', ')}{t.unmatched.length > 4 ? '…' : ''}</p>{/if}
    {/each}
    <button onclick={chooseTracks}>Load a track file…</button>
    <p class="dim">Peaks, ChIP-seq or Term-seq signal, regions from other tools, mutations from Snippy or breseq. You can also drag the file onto the window.</p>
  </section>
</div>

<style>
  .presets { display: flex; flex-wrap: wrap; gap: 5px; }
  .trk {
    display: flex;
    gap: 8px;
    align-items: center;
    min-width: 0;
  }
  .trk label {
    flex: 1;
    min-width: 0;
  }
  .tn {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .nw {
    white-space: nowrap;
  }
  section {
    min-width: 0;
  }
  .warn {
    margin: 0 0 0 22px;
    color: var(--danger, #b4232a);
  }
  .menu {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    width: 330px;
    max-height: calc(calc(100 * var(--vh, 1vh)) - 140px);
    overflow-y: auto;
    padding: 4px 14px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 14px 40px rgb(10 20 30 / 0.2);
    z-index: 45;
    font-size: 13px;
    white-space: normal;
  }
  section {
    display: grid;
    gap: 6px;
    padding: 8px 0;
    border-bottom: 1px solid var(--line);
  }
  section:last-child {
    border-bottom: none;
  }
  h4 {
    margin: 2px 0;
    font-size: 12.5px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  label {
    display: flex;
    gap: 7px;
    align-items: center;
    cursor: pointer;
  }
  .seg {
    display: flex;
    gap: 4px;
    align-items: center;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .seg span {
    margin-right: 4px;
  }
  .seg button {
    height: 24px;
    padding: 0 8px;
    font-size: 12px;
  }
  .seg button.on {
    background: var(--selected-bg);
    font-weight: 700;
    color: var(--ink);
  }
  .samples {
    display: grid;
    gap: 4px;
    margin-top: 4px;
  }
  .samples i {
    width: 8px;
    height: 8px;
    border-radius: 4px;
    display: inline-block;
  }
  .quick {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .link {
    border: none;
    background: none;
    padding: 0;
    height: auto;
    color: var(--accent);
    font-size: 12px;
  }
  .dim {
    color: var(--ink-muted);
    font-size: 12px;
  }
</style>
