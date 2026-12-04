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
  import DEPanel from './components/DEPanel.svelte';
  import SampleQC from './components/SampleQC.svelte';
  import ContigTable from './components/ContigTable.svelte';
  import NovelPanel from './components/NovelPanel.svelte';
  import PredictPanel from './components/PredictPanel.svelte';
  import CodonPanel from './components/CodonPanel.svelte';
  import MapPanel from './components/MapPanel.svelte';
  import { resetPredictions } from './lib/predict.svelte';
  import { addTrackFiles, addTrackPaths, isTrackFile, resetTracks } from './lib/tracks.svelte';
  import VariantsPanel from './components/VariantsPanel.svelte';
  import TracksMenu from './components/TracksMenu.svelte';
  import SequencePane from './components/SequencePane.svelte';
  import HelpCenter from './components/HelpCenter.svelte';
  import HelpButton from './components/HelpButton.svelte';
  import { rna, addBams, refreshSamples, resetSamples } from './lib/samples.svelte';
  import { call, chooseFile, exampleDir, isDesktop, openFileObject, openPath, GENOME_EXTENSIONS, PROJECT_EXTENSIONS } from './lib/api';
  import { loadProject, saveProject } from './lib/project';
  import { saveBinary, slug } from './lib/figure';
  import { exportGenbank } from './lib/edit';
  import {
    app,
    currentRecord,
    historyBack,
    historyForward,
    isDark,
    notify,
    openHelp,
    pan,
    recordPlace,
    resetHistory,
    saveSettings,
    selectFeature,
    setGenome,
    setView,
    stepFeature,
    stepRecord,
    zoom,
  } from './lib/store.svelte';
  import { kindStyle } from './lib/colors';
  import { bp, num } from './lib/format';
  import type { GenomeInfo } from './lib/types';

  let search: SearchBox;
  let track = $state<TrackView>();
  let fileInput: HTMLInputElement;
  let dragOver = $state(false);
  let settingsOpen = $state(false);
  let tracksOpen = $state(false);
  let analysisOpen = $state(false);
  const ANALYSES: { id: BottomTab | 'primers' | 'image' | 'genbank'; label: string; desc: string }[] = [
    { id: 'expression', label: 'Gene expression', desc: 'Reads per gene as counts, CPM, TPM or RPKM; antisense %' },
    { id: 'de', label: 'Differential expression', desc: 'Built-in test or DESeq2 (R); volcano, MA plot, heatmap' },
    { id: 'novel', label: 'Unannotated transcripts', desc: 'Small RNAs, antisense RNAs and UTRs outside the annotation' },
    { id: 'map', label: 'Genome map', desc: 'Circular map with genes, GC content, GC skew, fold changes' },
    { id: 'codons', label: 'Codon usage & ORFs', desc: 'CAI, ENC, GC3, atypical genes; ORFs not in the annotation' },
    { id: 'regulation', label: 'Operons & regulation', desc: 'Operons (with RNA-seq), promoters, RBS, terminators, motif search' },
    { id: 'variants', label: 'Variants (VCF)', desc: 'Mutations from a VCF file with their effect on genes (missense, nonsense, frameshift…)' },
    { id: 'qc', label: 'Sample QC', desc: 'Library quality, PCA, correlation between samples' },
    { id: 'contigs', label: 'Contig summary', desc: 'Length, GC, genes and RNA-seq depth of each contig' },
    { id: 'features', label: 'Feature table', desc: 'All annotated features: filter, sort, export' },
    { id: 'primers', label: 'qPCR primers', desc: 'Select a gene or a region: primers appear in the right panel' },
    { id: 'image', label: 'Save image of the view', desc: 'PNG at 3× resolution; plots have their own SVG/PNG buttons' },
    { id: 'genbank', label: 'Save annotation (GenBank)', desc: 'Write all records with your added or edited features to a GenBank file' },
  ];
  function runAnalysis(id: (typeof ANALYSES)[number]['id']) {
    analysisOpen = false;
    if (id === 'primers') {
      openHelp('primers');
      return;
    }
    if (id === 'image') {
      saveViewImage();
      return;
    }
    if (id === 'genbank') {
      exportGenbank();
      return;
    }
    app.tableOpen = true;
    bottomTab = id;
  }
  let warningsOpen = $state(false);
  let tableH = $state(Math.round(Math.max(250, window.innerHeight * 0.33)));
  let railTab = $state<'contigs' | 'samples'>('contigs');
  type BottomTab = 'features' | 'expression' | 'de' | 'novel' | 'regulation' | 'codons' | 'map' | 'variants' | 'qc' | 'contigs';
  let bottomTab = $state<BottomTab>('features');
  let tableMax = $state(false);
  const BOTTOM_TABS: { id: BottomTab; label: string; help: string; tip: string }[] = [
    { id: 'features', label: 'Features', help: 'features', tip: 'All annotated features: filter, sort, export' },
    { id: 'expression', label: 'Gene expression', help: 'normalization', tip: 'Reads per gene in each sample, as counts, CPM, TPM or RPKM' },
    { id: 'de', label: 'Differential expression', help: 'differential-expression', tip: 'Which genes change between two conditions' },
    { id: 'novel', label: 'Unannotated transcripts', help: 'unannotated', tip: 'RNA from regions without an annotated gene: small RNAs, antisense RNAs, UTRs' },
    { id: 'map', label: 'Genome map', help: 'genome-map', tip: 'Circular map: genes, GC content and GC skew; genes coloured by fold change' },
    { id: 'codons', label: 'Codons & ORFs', help: 'codon-usage', tip: 'Codon usage (CAI, ENC, GC3), atypical genes, open reading frames missing from the annotation' },
    { id: 'regulation', label: 'Operons & regulation', help: 'operons', tip: 'Predicted operons, promoters, ribosome binding sites, terminators; motif search' },
    { id: 'variants', label: 'Variants', help: 'variants', tip: 'Mutations from a VCF file and their effect on genes' },
    { id: 'qc', label: 'Sample QC', help: 'qc', tip: 'Are the libraries healthy? Do replicates agree?' },
    { id: 'contigs', label: 'Contigs', help: 'contigs', tip: 'Length, GC, genes and RNA-seq depth of every contig' },
  ];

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
    resetPredictions();
    resetTracks();
    setGenome(g);
    refreshSamples().then(() => {
      if (rna.samples.length) {
        railTab = 'samples';
        app.railOpen = true;
      }
    });
    notify(`Opened ${g.name}: ${g.records.length} ${g.records.length === 1 ? 'sequence' : 'sequences'}, ${num(g.featureCount)} features`);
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
      notify(`Cannot open the file: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    } finally {
      app.busy = false;
    }
  }

  const isProject = (name: string) => /\.(gbx|locus)$/i.test(name);

  async function saveViewImage() {
    if (!track || !rec) return;
    try {
      const png = await track.exportPng(3);
      const name = `${slug(rec.name)}_${Math.floor(app.start) + 1}-${Math.floor(app.end)}.png`;
      if (await saveBinary(name, png, 'png', 'PNG image')) notify(`Saved ${name}`);
    } catch (e) {
      notify(`Cannot save the image: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }

  /** Open the bundled example: a small genome with 3 control and 3 heat samples. */
  async function tryExample() {
    try {
      const dir = await exampleDir();
      const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/';
      const p = (f: string) => dir.replace(/[\\/]$/, '') + sep + f;
      await run(() => openPath(p('example_genome.gbk')));
      if (!app.genome) return;
      await addBams(['control_1', 'control_2', 'control_3', 'heat_1', 'heat_2', 'heat_3'].map((n) => p(`${n}.bam`)));
      railTab = 'samples';
      app.railOpen = true;
      app.tableOpen = true;
      bottomTab = 'de';
      tableH = Math.round(Math.max(280, window.innerHeight * 0.34));
      notify('Example loaded: 3 control and 3 heat-shock samples. Open the Guide (?) to learn what each panel shows.', 'info', 9000);
    } catch (e) {
      notify(`Cannot open the example data: ${e instanceof Error ? e.message : e}`, 'error', 9000);
    }
  }

  async function openProjectText(text: string, path: string) {
    app.busy = true;
    try {
      const prev = app.genome;
      await loadProject(text, path, (g) => {
        loaded(g);
        if (prev && prev.id !== g.id) call('close_genome', { genomeId: prev.id }).catch(() => {});
      });
    } catch (e) {
      notify(`Cannot open the project: ${e instanceof Error ? e.message : e}`, 'error', 9000);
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
    if (isTrackFile(path) && app.genome) return addTrackPaths([path]);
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
    else if (isTrackFile(f.name) && app.genome) addTrackFiles([f]);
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
    if (e.key === 'F1' || (!typing && e.key === '?')) {
      e.preventDefault();
      if (app.help.open && e.key === '?') app.help.open = false;
      else openHelp(app.help.topic ?? 'getting-started');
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
      case 'PageDown':
        stepRecord(1);
        e.preventDefault();
        return;
      case 'PageUp':
        stepRecord(-1);
        e.preventDefault();
        return;
      case 'Escape':
        if (app.help.open) {
          app.help.open = false;
          return;
        }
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
    else if (isTrackFile(f.name) && app.genome) addTrackFiles([...(e.dataTransfer?.files ?? [])].filter((x) => isTrackFile(x.name)));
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
              if (path.toLowerCase().endsWith('.bam') && app.genome) addBams(p.paths.filter((x) => x.toLowerCase().endsWith('.bam')));
              else if (isTrackFile(path) && app.genome) addTrackPaths(p.paths.filter(isTrackFile));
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
    <div class="brand" aria-label="GBX - Genome Browser X">
      <svg viewBox="0 0 28 16" aria-hidden="true"><path d="M1 3h19l6 5-6 5H1z" /></svg>
      <span>GBX</span>
    </div>
    <button class="primary" onclick={openFile} disabled={app.busy}>{app.busy ? 'Opening…' : 'Open file'}</button>
    <button onclick={saveProject} disabled={!app.genome} title="Save project: genome, BAM files, conditions and position (Ctrl+S)">Save project</button>
    <input bind:this={fileInput} type="file" hidden accept={[...GENOME_EXTENSIONS, ...PROJECT_EXTENSIONS, 'bed', 'bedgraph', 'bdg', 'wig', 'vcf', 'gz'].map((e) => '.' + e).join(',')} onchange={onFilePicked} />
    <div class="nav" role="group" aria-label="History">
      <button class="icon" onclick={historyBack} disabled={!app.genome} title="Back (Alt+←)" aria-label="Back">‹</button>
      <button class="icon" onclick={historyForward} disabled={!app.genome} title="Forward (Alt+→)" aria-label="Forward">›</button>
    </div>
    <SearchBox bind:this={search} />
    <div class="nav" role="group" aria-label="Zoom">
      <button class="icon" onclick={() => { zoom(2); recordPlace(); }} disabled={!app.genome} title="Zoom out (−)" aria-label="Zoom out">−</button>
      <button class="icon" onclick={() => { zoom(0.5); recordPlace(); }} disabled={!app.genome} title="Zoom in (+)" aria-label="Zoom in">+</button>
      <button onclick={() => { setView(0, rec?.length ?? 1); recordPlace(); }} disabled={!app.genome} title="Show the whole sequence (0)">All</button>
    </div>
    <div class="spacer"></div>
    <div class="nav" role="group" aria-label="Panels">
      <button class="toggle" class:on={app.railOpen} onclick={() => (app.railOpen = !app.railOpen)} title="Contigs and samples (left)">Left</button>
      <button class="toggle" class:on={app.settings.showSeqPane} onclick={() => { app.settings.showSeqPane = !app.settings.showSeqPane; saveSettings(); }} title="Sequence pane: bases and six-frame translation under the view">Sequence</button>
      <button class="toggle" class:on={app.tableOpen} onclick={() => (app.tableOpen = !app.tableOpen)} title="Tables and analyses (bottom)">Tables</button>
      <button class="toggle" class:on={app.detailOpen} onclick={() => (app.detailOpen = !app.detailOpen)} title="Details of the selected gene (right)">Details</button>
    </div>
    <div class="analysis-wrap">
      <button class="toggle" class:on={analysisOpen} onclick={() => (analysisOpen = !analysisOpen)} disabled={!app.genome} aria-expanded={analysisOpen} title="All analyses in one place">Analysis ▾</button>
      {#if analysisOpen}
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="veil" onclick={() => (analysisOpen = false)}></div>
        <div class="amenu" role="menu">
          {#each ANALYSES as a (a.id)}
            <button role="menuitem" onclick={() => runAnalysis(a.id)}><strong>{a.label}</strong><span>{a.desc}</span></button>
          {/each}
        </div>
      {/if}
    </div>
    <button class="guide-btn" class:on={app.help.open} onclick={() => (app.help.open ? (app.help.open = false) : openHelp(app.help.topic ?? 'getting-started'))} title="Guide: what every panel does and how to read the results (F1)">
      <span aria-hidden="true">?</span> Guide
    </button>
    <div class="settings-wrap">
      <button class="icon" onclick={() => (settingsOpen = !settingsOpen)} aria-expanded={settingsOpen} title="Settings" aria-label="Settings">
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
            <button role="tab" aria-selected={railTab === 'contigs'} class:on={railTab === 'contigs'} onclick={() => (railTab = 'contigs')}>
              Contigs <span>{app.genome.records.length}</span>
            </button>
            <button role="tab" aria-selected={railTab === 'samples'} class:on={railTab === 'samples'} onclick={() => (railTab = 'samples')}>
              Samples <span>{rna.samples.length}</span>
            </button>
          </div>
          {#if railTab === 'contigs'}<ContigRail />{:else}<SamplesPanel />{/if}
        </div>
      {/if}
      <div
        class="center"
        style:grid-template-rows={app.tableOpen ? (tableMax ? 'auto 0px 0px 6px 1fr' : `auto 1fr auto 6px ${tableH}px`) : 'auto 1fr auto'}
      >
        <div class="record-head">
          <div class="title">
            <strong>{rec?.name}</strong>
            <span class="def">{rec?.definition}</span>
            {#if app.genome.records.length > 1}
              <span class="recnav">
                <button class="icon sm" onclick={() => stepRecord(-1)} disabled={app.record === 0} title="Previous contig (PageUp)" aria-label="Previous contig">‹</button>
                <span>{app.record + 1}/{app.genome.records.length}</span>
                <button class="icon sm" onclick={() => stepRecord(1)} disabled={app.record === app.genome.records.length - 1} title="Next contig (PageDown)" aria-label="Next contig">›</button>
              </span>
            {/if}
            <span class="legend" aria-label="Colour legend">
              {#each legend as [k] (k)}<span><i style:background={kindStyle(k).fill}></i>{k}</span>{/each}
              <span><i class="pseudo"></i>pseudo</span>
              <span class="tracks-wrap">
                <button class="sm imgbtn" class:on={tracksOpen} onclick={() => (tracksOpen = !tracksOpen)} aria-expanded={tracksOpen} title="Choose what the view shows: GC plots, reading frames, sequence, each BAM track…">Tracks ▾</button>
                {#if tracksOpen}<TracksMenu onclose={() => (tracksOpen = false)} />{/if}
              </span>
              <button class="sm imgbtn" onclick={saveViewImage} title="Save the view, with all its tracks, as a high-resolution PNG image (3× screen resolution)">Save image</button>
              <HelpButton id="locus-view" />
            </span>
          </div>
          <Overview />
        </div>
        <div class="tv"><TrackView bind:this={track} /></div>
        {#if app.settings.showSeqPane && rec?.hasSequence && !(app.tableOpen && tableMax)}<SequencePane />{:else}<div></div>{/if}
        {#if app.tableOpen}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="splitter" onmousedown={startResize} title="Drag to resize"></div>
          <div class="bottom">
            <div class="tabs" role="tablist">
              {#each BOTTOM_TABS as t (t.id)}
                <button role="tab" aria-selected={bottomTab === t.id} class:on={bottomTab === t.id} onclick={() => (bottomTab = t.id)} title={t.tip}>
                  {t.label}
                  {#if t.id === 'expression' && rna.samples.length}<span>{rna.samples.length}</span>{/if}
                  {#if t.id === 'contigs'}<span>{app.genome.records.length}</span>{/if}
                </button>
              {/each}
              <span class="tabsp"></span>
              <HelpButton id={BOTTOM_TABS.find((t) => t.id === bottomTab)?.help ?? 'getting-started'} />
              <button class="icon sm" onclick={() => (tableMax = !tableMax)} title={tableMax ? 'Restore the view' : 'Enlarge the table'} aria-label={tableMax ? 'Restore' : 'Enlarge'}>{tableMax ? '▾' : '▴'}</button>
            </div>
            {#if bottomTab === 'features'}<FeatureTable />
            {:else if bottomTab === 'expression'}<CountsTable />
            {:else if bottomTab === 'de'}<DEPanel />
            {:else if bottomTab === 'novel'}<NovelPanel />
            {:else if bottomTab === 'regulation'}<PredictPanel />
            {:else if bottomTab === 'variants'}<VariantsPanel />
            {:else if bottomTab === 'codons'}<CodonPanel />
            {:else if bottomTab === 'map'}<MapPanel />
            {:else if bottomTab === 'qc'}<SampleQC />
            {:else}<ContigTable />{/if}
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
        <h1>Open a genome</h1>
        <p>GenBank (also NCBI files with many contigs), EMBL, GFF3 or FASTA, also compressed as .gz, or a saved .gbx project. Drop the file here or choose it from disk.</p>
        <div class="startbtns">
          <button class="primary big" onclick={openFile} disabled={app.busy}>{app.busy ? 'Opening…' : 'Choose a file'}</button>
          <button class="big" onclick={tryExample} disabled={app.busy}>Try the example data</button>
        </div>
        <p class="exnote">The example is a small simulated bacterial genome with three control and three heat-shock RNA-seq samples, to try every function.</p>
      </div>
      <section class="steps" aria-label="Getting started">
        <h2>What you can do <HelpButton id="getting-started" label="Getting started guide" /></h2>
        <ol>
          <li><strong>Explore the genome.</strong> Search genes by name, locus tag or product across all contigs; read genes, reading frames, DNA and protein. <HelpButton id="locus-view" /></li>
          <li><strong>Add RNA-seq data.</strong> Load BAM files, give each sample a condition; see coverage and individual reads. <HelpButton id="rnaseq-basics" /></li>
          <li><strong>Measure expression.</strong> Reads per gene counted like featureCounts, as CPM, TPM or RPKM. <HelpButton id="normalization" /></li>
          <li><strong>Compare conditions.</strong> A DESeq2-style test with MA and volcano plots, and sample quality checks with PCA. <HelpButton id="differential-expression" /></li>
          <li><strong>Design qPCR primers</strong> to validate a gene, checked for specificity on the whole genome. <HelpButton id="primers" /></li>
        </ol>
        <p class="keys">Shortcuts: <kbd>Ctrl</kbd>+<kbd>O</kbd> open · <kbd>/</kbd> search · <kbd>←</kbd><kbd>→</kbd> move · <kbd>+</kbd><kbd>−</kbd> zoom · <kbd>[</kbd><kbd>]</kbd> previous/next gene · <kbd>PgUp</kbd><kbd>PgDn</kbd> previous/next contig · <kbd>Shift</kbd>+drag select a region · <kbd>F1</kbd> guide</p>
      </section>
    </main>
  {/if}

  <footer class="status">
    {#if app.genome}
      <span class="file" title={app.genome.path}>{app.genome.name}</span>
      <span>{app.genome.format.toUpperCase()}</span>
      <span>{bp(app.genome.totalLength)} in {app.genome.records.length} {app.genome.records.length === 1 ? 'sequence' : 'sequences'}</span>
      {#if rec}
        <span class="num">View {num(app.start + 1)}–{num(app.end)} ({bp(app.end - app.start)})</span>
        {#if app.hoverPos !== null}<span class="num">Cursor {rec.name}:{num(Math.floor(app.hoverPos) + 1)}</span>{/if}
      {/if}
      {#if app.edits}
        <button class="warnbtn" onclick={exportGenbank} title="The annotation has changes not yet saved">{app.edits} unsaved annotation change{app.edits === 1 ? '' : 's'}: save GenBank</button>
      {/if}
      {#if app.genome.warnings.length}
        <button class="warnbtn" onclick={() => (warningsOpen = !warningsOpen)}>{app.genome.warnings.length} warnings</button>
      {/if}
    {:else}
      <span>No file open</span>
    {/if}
    <span class="spacer"></span>
    {#if app.message}<span class="msg" class:error={app.messageKind === 'error'} role="status">{app.message}</span>{/if}
  </footer>

  {#if warningsOpen && app.genome}
    <div class="warnings" role="dialog" aria-label="Reading warnings">
      <header>
        <strong>Warnings while reading the file</strong>
        <button class="icon" onclick={() => (warningsOpen = false)} aria-label="Close">×</button>
      </header>
      <ul>
        {#each app.genome.warnings as w, i (i)}<li>{w}</li>{/each}
      </ul>
    </div>
  {/if}

  {#if dragOver && app.genome}
    <div class="dropveil">Drop to open the file</div>
  {/if}

  {#if app.help.open}<HelpCenter />{/if}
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
    align-items: center;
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
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    align-content: center;
    gap: 28px;
    padding: 24px;
    background: var(--track-bg);
    overflow-y: auto;
  }
  .startbtns {
    display: flex;
    gap: 10px;
    justify-content: center;
    flex-wrap: wrap;
  }
  .drop .exnote {
    font-size: 12.5px;
    margin: 14px auto 0;
  }
  .steps {
    max-width: 470px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 14px;
    padding: 20px 24px;
  }
  .steps h2 {
    font-size: 16px;
    margin: 0 0 10px;
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .steps ol {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 9px;
    font-size: 13.5px;
    line-height: 1.5;
  }
  .steps .keys {
    margin: 14px 0 0;
    font-size: 12px;
    color: var(--ink-muted);
    line-height: 1.8;
  }
  .tv {
    min-height: 0;
    overflow: hidden;
  }
  .recnav {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--ink-muted);
    flex: none;
    align-self: center;
  }
  .icon.sm {
    height: 22px;
    width: 22px;
    min-width: 22px;
    font-size: 14px;
  }
  .analysis-wrap {
    position: relative;
  }
  .veil {
    position: fixed;
    inset: 0;
    z-index: 44;
  }
  .amenu {
    position: absolute;
    right: 0;
    top: calc(100% + 6px);
    width: 340px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 14px 40px rgb(10 20 30 / 0.2);
    z-index: 45;
    padding: 6px;
    display: grid;
    gap: 2px;
  }
  .amenu button {
    height: auto;
    border: none;
    background: none;
    text-align: left;
    padding: 7px 10px;
    border-radius: 7px;
    display: grid;
    gap: 2px;
    white-space: normal;
  }
  .amenu button:hover {
    background: var(--selected-bg);
  }
  .amenu strong {
    font-size: 13px;
  }
  .amenu span {
    font-size: 12px;
    color: var(--ink-muted);
  }
  .tracks-wrap {
    position: relative;
  }
  .imgbtn.on {
    border-color: var(--accent);
    background: var(--selected-bg);
  }
  .imgbtn {
    height: 22px;
    padding: 0 8px;
    font-size: 11.5px;
  }
  .tabsp {
    flex: 1;
  }
  .tabs :global(.help) {
    align-self: center;
    margin-right: 4px;
  }
  .tabs .icon.sm {
    align-self: center;
    margin-bottom: 2px;
  }
  .guide-btn {
    display: flex;
    gap: 6px;
    align-items: center;
    font-weight: 700;
  }
  .guide-btn span {
    width: 18px;
    height: 18px;
    line-height: 18px;
    border-radius: 9px;
    background: var(--accent);
    color: var(--accent-ink);
    font-size: 12px;
    text-align: center;
  }
  .guide-btn.on {
    border-color: var(--accent);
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
