<script lang="ts">
  import { onMount } from 'svelte';
  import TrackView from './components/TrackView.svelte';
  import Overview from './components/Overview.svelte';
  import ContigRail from './components/ContigRail.svelte';
  import SearchBox from './components/SearchBox.svelte';
  import DetailPanel from './components/DetailPanel.svelte';
  import FeatureTable from './components/FeatureTable.svelte';
  import Settings from './components/Settings.svelte';
  import SamplesPanel from './components/SamplesPanel.svelte';
  import CountsTable from './components/CountsTable.svelte';
  import { rna, refreshSamples, resetSamples } from './lib/samples.svelte';
  import { call, chooseFile, isDesktop, openFileObject, openPath, GENOME_EXTENSIONS, PROJECT_EXTENSIONS } from './lib/api';
  import { loadProject, saveProject } from './lib/project';
  import {
    app,
    currentRecord,
    historyBack,
    historyForward,
    isDark,
    notify,
    pan,
    recordPlace,
    resetHistory,
    selectFeature,
    setGenome,
    setView,
    stepFeature,
    zoom,
  } from './lib/store.svelte';
  import { kindStyle } from './lib/colors';
  import { bp, num } from './lib/format';
  import type { GenomeInfo } from './lib/types';

  let search: SearchBox;
  let fileInput: HTMLInputElement;
  let dragOver = $state(false);
  let settingsOpen = $state(false);
  let warningsOpen = $state(false);
  let tableH = $state(250);
  let railTab = $state<'contig' | 'campioni'>('contig');
  let bottomTab = $state<'feature' | 'conteggi'>('feature');

  const rec = $derived(currentRecord());
  // the side panel opens when there is something to show, so the view gets the width
  const showDetail = $derived(app.detailOpen && (app.detail !== null || app.region !== null));
  const legend = $derived(
    (app.genome?.kinds ?? [])
      .filter(([k]) => k !== 'source' && !(k === 'gene' && app.settings.mergeGenes) && !app.settings.hiddenKinds.includes(k))
      .slice(0, 7),
  );

  // theme
  $effect(() => {
    void app.settings.theme;
    document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
  });

  function loaded(g: GenomeInfo) {
    resetHistory();
    resetSamples();
    setGenome(g);
    refreshSamples().then(() => {
      if (rna.samples.length) {
        railTab = 'campioni';
        app.railOpen = true;
      }
    });
    notify(`Aperto ${g.name}: ${g.records.length} ${g.records.length === 1 ? 'sequenza' : 'sequenze'}, ${num(g.featureCount)} feature`);
  }

  async function run(task: () => Promise<GenomeInfo | null>) {
    app.busy = true;
    try {
      const g = await task();
      if (g) {
        const prev = app.genome;
        loaded(g);
        if (prev && prev.id !== g.id) call('close_genome', { genomeId: prev.id }).catch(() => {});
      }
    } catch (e) {
      notify(`Impossibile aprire il file: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    } finally {
      app.busy = false;
    }
  }

  const isProject = (name: string) => name.toLowerCase().endsWith('.locus');

  async function openProjectText(text: string, path: string) {
    app.busy = true;
    try {
      const prev = app.genome;
      await loadProject(text, path, (g) => {
        loaded(g);
        if (prev && prev.id !== g.id) call('close_genome', { genomeId: prev.id }).catch(() => {});
      });
    } catch (e) {
      notify(`Impossibile aprire il progetto: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    } finally {
      app.busy = false;
    }
  }

  /** Open a genome or a project from a path (desktop, drag and drop). */
  async function openAnyPath(path: string) {
    if (isProject(path)) {
      const text = await call<string>('read_text', { path });
      return openProjectText(text, path);
    }
    return run(() => openPath(path));
  }

  async function openFile() {
    if (isDesktop) {
      const p = await chooseFile();
      if (p) openAnyPath(p);
    } else fileInput.click();
  }

  async function onFilePicked() {
    const f = fileInput.files?.[0];
    fileInput.value = '';
    if (!f) return;
    if (isProject(f.name)) openProjectText(await f.text(), f.name);
    else run(() => openFileObject(f));
  }

  function onKey(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    const typing = t && (t.tagName === 'INPUT' || t.tagName === 'SELECT' || t.tagName === 'TEXTAREA');
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === 'o') {
      e.preventDefault();
      openFile();
      return;
    }
    if (mod && e.key.toLowerCase() === 's') {
      e.preventDefault();
      if (app.genome) saveProject();
      return;
    }
    if ((mod && e.key.toLowerCase() === 'f') || (!typing && e.key === '/')) {
      e.preventDefault();
      search?.focus();
      return;
    }
    if (typing || !app.genome) return;
    const span = app.end - app.start;
    if (e.altKey && e.key === 'ArrowLeft') return historyBack();
    if (e.altKey && e.key === 'ArrowRight') return historyForward();
    if (t && t.getAttribute('role') === 'grid') return; // table handles its own arrows
    switch (e.key) {
      case 'ArrowLeft':
        pan(-span * (e.shiftKey ? 0.8 : 0.2));
        break;
      case 'ArrowRight':
        pan(span * (e.shiftKey ? 0.8 : 0.2));
        break;
      case '+':
      case '=':
        zoom(0.5);
        break;
      case '-':
      case '_':
        zoom(2);
        break;
      case 'Home':
        setView(0, span);
        break;
      case 'End':
        setView((rec?.length ?? 0) - span, rec?.length ?? 0);
        break;
      case '0':
        setView(0, rec?.length ?? 1);
        break;
      case ']':
        stepFeature(1);
        e.preventDefault();
        return;
      case '[':
        stepFeature(-1);
        e.preventDefault();
        return;
      case 'Escape':
        selectFeature(null);
        app.region = null;
        settingsOpen = false;
        return;
      default:
        return;
    }
    e.preventDefault();
    recordPlace();
  }

  function onDrop(e: DragEvent) {
    e.preventDefault();
    dragOver = false;
    if (isDesktop) return; // handled by the native drag-drop event
    const f = e.dataTransfer?.files?.[0];
    if (!f) return;
    if (isProject(f.name)) f.text().then((t) => openProjectText(t, f.name));
    else run(() => openFileObject(f));
  }

  function startResize(e: MouseEvent) {
    const y0 = e.clientY, h0 = tableH;
    const move = (ev: MouseEvent) => (tableH = Math.max(120, Math.min(window.innerHeight - 260, h0 - (ev.clientY - y0))));
    window.addEventListener('mousemove', move);
    window.addEventListener('mouseup', () => window.removeEventListener('mousemove', move), { once: true });
  }

  onMount(() => {
    // a genome may already be open (file passed on the command line)
    call<GenomeInfo[]>('list_genomes')
      .then((list) => {
        if (list.length && !app.genome) loaded(list[list.length - 1]);
      })
      .catch(() => {});
    let unlisten: (() => void) | undefined;
    let unlistenOpened: (() => void) | undefined;
    if (isDesktop) {
      import('@tauri-apps/api/event').then(async ({ listen }) => {
        unlistenOpened = await listen<GenomeInfo>('genome-opened', (ev) => loaded(ev.payload));
      });
      import('@tauri-apps/api/webview').then(async ({ getCurrentWebview }) => {
        unlisten = await getCurrentWebview().onDragDropEvent((ev) => {
          const p = ev.payload;
          if (p.type === 'enter' || p.type === 'over') dragOver = true;
          else if (p.type === 'leave') dragOver = false;
          else if (p.type === 'drop') {
            dragOver = false;
            if (p.paths[0]) {
              const path = p.paths[0];
              if (path.toLowerCase().endsWith('.bam') && app.genome) import('./lib/samples.svelte').then((m) => m.addBams(p.paths.filter((x) => x.toLowerCase().endsWith('.bam'))));
              else openAnyPath(path);
            }
          }
        });
      });
    }
    return () => {
      unlisten?.();
      unlistenOpened?.();
    };
  });
</script>

<svelte:window onkeydown={onKey} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="app"
  ondragover={(e) => {
    e.preventDefault();
    dragOver = true;
  }}
  ondragleave={(e) => {
    if (e.relatedTarget === null) dragOver = false;
  }}
  ondrop={onDrop}
>
  <header class="top">
    <div class="brand" aria-label="Locus">
      <svg viewBox="0 0 28 16" aria-hidden="true"><path d="M1 3h19l6 5-6 5H1z" /></svg>
      <span>Locus</span>
    </div>
    <button class="primary" onclick={openFile} disabled={app.busy}>{app.busy ? 'Apertura…' : 'Apri file'}</button>
    <button onclick={saveProject} disabled={!app.genome} title="Salva progetto: genoma, BAM, condizioni e posizione (Ctrl+S)">Salva progetto</button>
    <input bind:this={fileInput} type="file" hidden accept={[...GENOME_EXTENSIONS, ...PROJECT_EXTENSIONS].map((e) => '.' + e).join(',')} onchange={onFilePicked} />
    <div class="nav" role="group" aria-label="Cronologia">
      <button class="icon" onclick={historyBack} disabled={!app.genome} title="Indietro (Alt+←)" aria-label="Indietro">‹</button>
      <button class="icon" onclick={historyForward} disabled={!app.genome} title="Avanti (Alt+→)" aria-label="Avanti">›</button>
    </div>
    <SearchBox bind:this={search} />
    <div class="nav" role="group" aria-label="Zoom">
      <button class="icon" onclick={() => { zoom(2); recordPlace(); }} disabled={!app.genome} title="Riduci (−)" aria-label="Riduci zoom">−</button>
      <button class="icon" onclick={() => { zoom(0.5); recordPlace(); }} disabled={!app.genome} title="Ingrandisci (+)" aria-label="Aumenta zoom">+</button>
      <button onclick={() => { setView(0, rec?.length ?? 1); recordPlace(); }} disabled={!app.genome} title="Mostra tutta la sequenza (0)">Tutto</button>
    </div>
    <div class="spacer"></div>
    <div class="nav" role="group" aria-label="Pannelli">
      <button class="toggle" class:on={app.railOpen} onclick={() => (app.railOpen = !app.railOpen)} title="Elenco contig">Contig</button>
      <button class="toggle" class:on={app.tableOpen} onclick={() => (app.tableOpen = !app.tableOpen)} title="Tabella delle feature">Tabella</button>
      <button class="toggle" class:on={app.detailOpen} onclick={() => (app.detailOpen = !app.detailOpen)} title="Pannello dettagli">Dettagli</button>
    </div>
    <div class="settings-wrap">
      <button class="icon" onclick={() => (settingsOpen = !settingsOpen)} aria-expanded={settingsOpen} title="Impostazioni" aria-label="Impostazioni">
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 6h9M15 6h2M3 14h2M8 14h9" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" /><circle cx="13.5" cy="6" r="2" fill="none" stroke="currentColor" stroke-width="1.7" /><circle cx="6.5" cy="14" r="2" fill="none" stroke="currentColor" stroke-width="1.7" /></svg>
      </button>
      {#if settingsOpen}
        <Settings onclose={() => (settingsOpen = false)} />
      {/if}
    </div>
  </header>

  {#if app.genome}
    <div class="main" class:no-rail={!app.railOpen} class:no-detail={!showDetail}>
      {#if app.railOpen}
        <div class="rail">
          <div class="tabs" role="tablist">
            <button role="tab" aria-selected={railTab === 'contig'} class:on={railTab === 'contig'} onclick={() => (railTab = 'contig')}>
              Contig <span>{app.genome.records.length}</span>
            </button>
            <button role="tab" aria-selected={railTab === 'campioni'} class:on={railTab === 'campioni'} onclick={() => (railTab = 'campioni')}>
              Campioni <span>{rna.samples.length}</span>
            </button>
          </div>
          {#if railTab === 'contig'}<ContigRail />{:else}<SamplesPanel />{/if}
        </div>
      {/if}
      <div class="center" style:grid-template-rows={app.tableOpen ? `auto 1fr 6px ${tableH}px` : 'auto 1fr'}>
        <div class="record-head">
          <div class="title">
            <strong>{rec?.name}</strong>
            <span class="def">{rec?.definition}</span>
            <span class="legend" aria-label="Legenda dei colori">
              {#each legend as [k] (k)}<span><i style:background={kindStyle(k).fill}></i>{k}</span>{/each}
              <span><i class="pseudo"></i>pseudo</span>
            </span>
          </div>
          <Overview />
        </div>
        <TrackView />
        {#if app.tableOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="splitter" onmousedown={startResize} title="Trascina per ridimensionare"></div>
          <div class="bottom">
            <div class="tabs" role="tablist">
              <button role="tab" aria-selected={bottomTab === 'feature'} class:on={bottomTab === 'feature'} onclick={() => (bottomTab = 'feature')}>Feature</button>
              <button role="tab" aria-selected={bottomTab === 'conteggi'} class:on={bottomTab === 'conteggi'} onclick={() => (bottomTab = 'conteggi')}>
                Conteggi per gene{#if rna.samples.length}<span>{rna.samples.length} campioni</span>{/if}
              </button>
            </div>
            {#if bottomTab === 'feature'}<FeatureTable />{:else}<CountsTable />{/if}
          </div>
        {/if}
      </div>
      {#if showDetail}<DetailPanel />{/if}
    </div>
  {:else}
    <main class="empty">
      <div class="drop" class:over={dragOver}>
        <svg class="glyph" viewBox="0 0 120 40" aria-hidden="true">
          <path d="M4 8h70l14 12-14 12H4z" class="g1" />
          <path d="M116 26H62l-10 7 10 7h54z" class="g2" transform="translate(0 -2)" />
        </svg>
        <h1>Apri un genoma</h1>
        <p>GenBank anche con molti record, EMBL, GFF3 o FASTA, anche compressi in .gz, oppure un progetto .locus salvato. Trascina qui il file oppure sceglilo dal disco.</p>
        <button class="primary big" onclick={openFile} disabled={app.busy}>{app.busy ? 'Apertura…' : 'Scegli un file'}</button>
        <p class="keys">Scorciatoie: <kbd>Ctrl</kbd>+<kbd>O</kbd> apri · <kbd>/</kbd> cerca · <kbd>←</kbd><kbd>→</kbd> sposta · <kbd>+</kbd><kbd>−</kbd> zoom · <kbd>[</kbd><kbd>]</kbd> feature precedente e successiva · <kbd>Maiusc</kbd>+trascina seleziona una regione</p>
      </div>
    </main>
  {/if}

  <footer class="status">
    {#if app.genome}
      <span class="file" title={app.genome.path}>{app.genome.name}</span>
      <span>{app.genome.format.toUpperCase()}</span>
      <span>{bp(app.genome.totalLength)} in {app.genome.records.length} {app.genome.records.length === 1 ? 'sequenza' : 'sequenze'}</span>
      {#if rec}
        <span class="num">Vista {num(app.start + 1)}–{num(app.end)} ({bp(app.end - app.start)})</span>
        {#if app.hoverPos !== null}<span class="num">Cursore {rec.name}:{num(Math.floor(app.hoverPos) + 1)}</span>{/if}
      {/if}
      {#if app.genome.warnings.length}
        <button class="warnbtn" onclick={() => (warningsOpen = !warningsOpen)}>{app.genome.warnings.length} avvisi</button>
      {/if}
    {:else}
      <span>Nessun file aperto</span>
    {/if}
    <span class="spacer"></span>
    {#if app.message}<span class="msg" class:error={app.messageKind === 'error'} role="status">{app.message}</span>{/if}
  </footer>

  {#if warningsOpen && app.genome}
    <div class="warnings" role="dialog" aria-label="Avvisi di lettura">
      <header>
        <strong>Avvisi durante la lettura</strong>
        <button class="icon" onclick={() => (warningsOpen = false)} aria-label="Chiudi">×</button>
      </header>
      <ul>
        {#each app.genome.warnings as w, i (i)}<li>{w}</li>{/each}
      </ul>
    </div>
  {/if}

  {#if dragOver && app.genome}
    <div class="dropveil">Rilascia per aprire il file</div>
  {/if}
</div>

<style>
  .app {
    display: grid;
    grid-template-rows: 54px 1fr 28px;
    height: 100vh;
    overflow: hidden;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px;
    background: var(--surface);
    border-bottom: 1px solid var(--line);
    min-width: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 700;
    font-size: 17px;
    letter-spacing: -0.01em;
    margin-right: 6px;
  }
  .brand svg {
    width: 26px;
    height: 15px;
    fill: var(--accent);
  }
  .nav {
    display: flex;
    gap: 4px;
  }
  .spacer {
    flex: 1;
  }
  .toggle {
    color: var(--ink-muted);
  }
  .toggle.on {
    color: var(--ink);
    background: var(--hover);
    border-color: transparent;
  }
  .settings-wrap {
    position: relative;
  }
  .main {
    display: grid;
    grid-template-columns: 272px minmax(0, 1fr) 350px;
    min-height: 0;
  }
  .main.no-rail {
    grid-template-columns: minmax(0, 1fr) 350px;
  }
  .main.no-detail {
    grid-template-columns: 272px minmax(0, 1fr);
  }
  .main.no-rail.no-detail {
    grid-template-columns: minmax(0, 1fr);
  }
  .center {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-height: 0;
    min-width: 0;
    overflow: hidden;
  }
  .center > :global(*) {
    min-width: 0;
    min-height: 0;
  }
  .record-head .title {
    display: flex;
    align-items: baseline;
    gap: 10px;
    padding: 9px 12px 7px;
    background: var(--panel);
    min-width: 0;
  }
  .title strong {
    font-size: 15px;
    white-space: nowrap;
  }
  .title .def {
    flex: 1;
    min-width: 0;
    color: var(--ink-muted);
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .legend {
    display: flex;
    gap: 12px;
    flex: none;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .legend span {
    display: flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }
  .legend i {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .legend i.pseudo {
    border: 1px solid var(--ink-muted);
    background: repeating-linear-gradient(135deg, var(--ink-muted) 0 1.5px, transparent 1.5px 4px);
  }
  .rail {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--panel);
    border-right: 1px solid var(--line);
  }
  .rail :global(.rail) {
    border-right: none;
  }
  .tabs {
    display: flex;
    gap: 2px;
    padding: 6px 8px 0;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
    flex: none;
  }
  .tabs button {
    height: 30px;
    border: none;
    border-radius: 6px 6px 0 0;
    background: none;
    color: var(--ink-muted);
    font-weight: 700;
    font-size: 12.5px;
    padding: 0 10px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tabs button.on {
    color: var(--ink);
    background: var(--surface);
    box-shadow: inset 0 -2px 0 var(--accent);
  }
  .tabs button span {
    font-weight: 400;
    color: var(--ink-muted);
    font-size: 11.5px;
  }
  .bottom {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .bottom > :global(section) {
    flex: 1;
    min-height: 0;
  }
  .splitter {
    cursor: row-resize;
    background: var(--panel);
    border-top: 1px solid var(--line);
  }
  .splitter:hover {
    background: var(--hover);
  }
  .empty {
    display: grid;
    place-items: center;
    padding: 24px;
    background: var(--track-bg);
  }
  .drop {
    max-width: 580px;
    text-align: center;
    padding: 44px 40px 36px;
    border: 1.5px dashed var(--line);
    border-radius: 14px;
    background: var(--surface);
  }
  .drop.over {
    border-color: var(--accent);
    background: var(--selected-bg);
  }
  .glyph {
    width: 132px;
    height: 44px;
    margin-bottom: 12px;
  }
  .glyph .g1 {
    fill: #3e6db5;
  }
  .glyph .g2 {
    fill: #c4462e;
    opacity: 0.9;
  }
  h1 {
    font-size: 26px;
    margin: 0 0 10px;
    letter-spacing: -0.01em;
  }
  .drop p {
    color: var(--ink-muted);
    line-height: 1.55;
    margin: 0 auto 22px;
    max-width: 44ch;
  }
  .drop .keys {
    margin: 22px 0 0;
    font-size: 12.5px;
  }
  .status {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 12px;
    font-size: 12px;
    color: var(--ink-muted);
    background: var(--panel);
    border-top: 1px solid var(--line);
    white-space: nowrap;
    overflow: hidden;
  }
  .status .file {
    color: var(--ink);
    font-weight: 700;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 260px;
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .warnbtn {
    height: 20px;
    font-size: 12px;
    padding: 0 8px;
    background: var(--warn-bg);
    color: var(--warn-ink);
    border: none;
  }
  .msg {
    color: var(--ink);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .msg.error {
    color: var(--stop);
    font-weight: 700;
  }
  .warnings {
    position: fixed;
    left: 12px;
    bottom: 36px;
    width: min(640px, calc(100vw - 24px));
    max-height: 50vh;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 14px 40px rgb(10 20 30 / 0.2);
    z-index: 30;
  }
  .warnings header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    border-bottom: 1px solid var(--line);
  }
  .warnings ul {
    margin: 0;
    padding: 8px 14px 12px 30px;
    overflow-y: auto;
    font-size: 12.5px;
    line-height: 1.5;
  }
  .dropveil {
    position: fixed;
    inset: 0;
    display: grid;
    place-items: center;
    font-size: 20px;
    font-weight: 700;
    color: var(--accent);
    background: color-mix(in srgb, var(--surface) 80%, transparent);
    border: 3px dashed var(--accent);
    z-index: 50;
    pointer-events: none;
  }
</style>
