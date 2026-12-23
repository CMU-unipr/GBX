<script lang="ts">
  import { onMount, untrack } from 'svelte';
  import { applyUiScale, currentUiScale, UI_SCALES, uiZoom } from './lib/ui-scale.svelte';
  import BookmarksMenu from './components/BookmarksMenu.svelte';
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
  import CommandPalette from './components/CommandPalette.svelte';
  import CaseBoard from './components/CaseBoard.svelte';
  import LocusNotebook from './components/LocusNotebook.svelte';
  import LocusCompare from './components/LocusCompare.svelte';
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
  import PanelsMenu from './components/PanelsMenu.svelte';
  import LegendMenu from './components/LegendMenu.svelte';
  import Tour from './components/Tour.svelte';
  import FeatureMenu from './components/FeatureMenu.svelte';
  import CheckPrimers from './components/CheckPrimers.svelte';
  import { checker } from './lib/primers.svelte';
  import { exportRnaReport } from './lib/report.svelte';
  import BatchPrimers from './components/BatchPrimers.svelte';
  import ExportDialog from './components/ExportDialog.svelte';
  import DbSearch from './components/DbSearch.svelte';
  import CoordsDialog from './components/CoordsDialog.svelte';
  import Databases from './components/Databases.svelte';
  import { dbs, databasesAreNew, refreshFiles } from './lib/databases.svelte';
  import { tools, history, undoEdit, redoEdit } from './lib/tools.svelte';
  import { exportGenomeReport } from './lib/report.svelte';
  import SimilarPanel from './components/SimilarPanel.svelte';
  import { sim, simHooks } from './lib/homology.svelte';
  import { tabs, addTab, stashActive, activate, dropTab, closeInEngine, tabLabel, hasSnapshot } from './lib/genomes.svelte';
  import { geneTools } from './lib/selection.svelte';
  import { update, checkForUpdate, skipThisVersion, downloadUrl, openLink } from './lib/update.svelte';
  import { addRecent, forgetRecent, loadRecent } from './lib/recent';
  import HelpCenter from './components/HelpCenter.svelte';
  import HelpButton from './components/HelpButton.svelte';
  import { rna, addBams, refreshSamples, resetSamples } from './lib/samples.svelte';
  import { call, chooseFile, exampleDir, isDesktop, openFileObject, openPath, GENOME_EXTENSIONS, PROJECT_EXTENSIONS } from './lib/api';
  import { exportSessionReport } from './lib/session-report';
  import { copyText } from './lib/api';
  import { locusCoordinates } from './lib/bookmarks';
  import { loadProject, saveProject } from './lib/project';
  import { saveBinary, slug } from './lib/figure';
  import { exportGenbank } from './lib/edit';
  import { toggleTheme,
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
    startLocusNote,
    stepFeature,
    stepRecord,
    zoom,
  } from './lib/store.svelte';
  import { kindStyle } from './lib/colors';
  import { bp, num } from './lib/format';
  import type { GenomeInfo } from './lib/types';

  let search = $state<SearchBox>();
  let track = $state<TrackView>();
  let fileInput: HTMLInputElement;
  let dragOver = $state(false);
  let openingExample = $state(false);
  let exampleNotice = $state('');
  let settingsOpen = $state(false);
  let tracksOpen = $state(false);
  let commandPalette = $state<{ open: () => Promise<void>; isOpen: () => boolean }>();
  let focusLayout = $state<{ railOpen: boolean; tableOpen: boolean; detailOpen: boolean } | null>(null);
  const ANALYSES: { id: BottomTab | 'primers' | 'image' | 'genbank' | 'session-report' | 'theme' | 'check-primers' | 'rna-report' | 'copy-coordinates' | 'tour' | 'check-update' | 'export' | 'genome-report' | 'db-search' | 'coords' | 'undo' | 'databases'; label: string; desc: string; aliases?: string[] }[] = [
    { id: 'case-board', label: 'Project overview', desc: 'Project status: RNA-seq scans, evidence, follow-up notes and recent bookmarks', aliases: ['riepilogo', 'dashboard', 'case board'] },
    { id: 'check-update', label: 'Check for a new version', desc: 'Ask GitHub whether a newer GBX has been published', aliases: ['update', 'aggiornamento', 'aggiorna', 'nuova versione', 'versione'] },
    { id: 'tour', label: 'Guided tour', desc: 'A one-minute tour of the main areas of GBX', aliases: ['tour', 'introduzione', 'come si usa', 'help'] },
    { id: 'copy-coordinates', label: 'Copy locus coordinates', desc: 'Copy the selected interval or visible window, 1-based inclusive', aliases: ['coordinate', 'copia posizione'] },
    { id: 'expression', label: 'Gene expression', desc: 'Reads per gene as counts, CPM, TPM or RPKM; antisense %' },
    { id: 'de', label: 'Differential expression', desc: 'Built-in test or DESeq2 (R); volcano, MA plot, heatmap' },
    { id: 'novel', label: 'Unannotated transcripts', desc: 'Small RNAs, antisense RNAs and UTRs outside the annotation' },
    { id: 'map', label: 'Genome map', desc: 'Circular map with genes, GC content, GC skew, fold changes' },
    { id: 'codons', label: 'Codon usage & ORFs', desc: 'CAI, ENC, GC3, atypical genes; ORFs not in the annotation' },
    { id: 'regulation', label: 'Operons & regulation', desc: 'Regulatory evidence by locus, operons, promoters, RBS, terminators and motif search' },
    { id: 'variants', label: 'Variants (VCF)', desc: 'Mutations from a VCF file with their effect on genes (missense, nonsense, frameshift…)' },
    { id: 'qc', label: 'Sample QC', desc: 'Library quality, PCA, correlation between samples', aliases: ['campioni', 'qualità'] },
    { id: 'notebook', label: 'Locus notebook', desc: 'Notes, tags and follow-up tasks attached to genomic coordinates', aliases: ['taccuino', 'appunti'] },
    { id: 'compare', label: 'Compare loci', desc: 'Two bookmarked or captured regions on one base-pair scale', aliases: ['confronta loci'] },
    { id: 'contigs', label: 'Contig summary', desc: 'Length, GC, genes and RNA-seq depth of each contig' },
    { id: 'features', label: 'Gene list', desc: 'One gene per row with locus tag and product; select several to save a multi-FASTA', aliases: ['feature table', 'elenco geni', 'fasta', 'multifasta'] },
    { id: 'similar', label: 'Similar sequences (BLAST-like)', desc: 'Find genes similar to the chosen ones in this and the other open genomes, on this computer', aliases: ['blast', 'blastp', 'blastn', 'omologia', 'omologhi', 'ortologhi', 'paraloghi', 'similarity', 'homology'] },
    { id: 'primers', label: 'Design primers', desc: 'For qPCR, TaqMan or PCR: select a gene or a region, primers appear in the right panel', aliases: ['qpcr primers', 'pcr', 'taqman', 'oligo'] },
    { id: 'check-primers', label: 'Check my primers', desc: 'Tm, structures, sites and products on this genome of primers you already have', aliases: ['in silico pcr', 'controlla primer', 'primer blast'] },
    { id: 'export', label: 'Export sequences and tables', desc: 'All genes, all proteins, regions between or before genes, gene table, GenBank, GFF3', aliases: ['esporta', 'multifasta', 'fasta', 'gff', 'gff3', 'intergenic', 'upstream', 'promoter regions', 'proteome', 'proteoma', 'download'] },
    { id: 'genome-report', label: 'Genome report (PDF)', desc: 'Size, GC, genes by type, coding density, codon use and a map of the genome', aliases: ['statistics', 'statistiche', 'general features', 'n50', 'gc content', 'riassunto'] },
    { id: 'db-search', label: 'Search the genes in my database', desc: 'Every gene against your FASTA file or another open genome: best hit per gene, shared and unique genes', aliases: ['blast', 'blastp', 'blastn', 'database', 'multifasta', 'best hit', 'reciprocal', 'ortologhi', 'orthologs', 'confronto genomi', 'compare genomes'] },
    { id: 'databases', label: 'Databases', desc: 'Your FASTA databases, and public ones (Swiss-Prot, MEROPS, TCDB, VFDB, CARD) with licence, citation and where to download them', aliases: ['database', 'db', 'swissprot', 'uniprot', 'tcdb', 'vfdb', 'card', 'merops', 'licenza', 'licence', 'license', 'setup'] },
    { id: 'coords', label: 'Select a region by coordinates', desc: 'Type the first and last base: sequence, translation and primers of that region', aliases: ['coordinate', 'region', 'regione', 'primer region', 'go to'] },
    { id: 'undo', label: 'Undo the last annotation change', desc: 'Also with Ctrl+Z (⌘Z on Mac); Ctrl+Y or Ctrl+Shift+Z does it again', aliases: ['annulla', 'redo', 'ripeti'] },
    { id: 'rna-report', label: 'RNA-seq report (PDF)', desc: 'Samples, quality, plots, genes that change and methods of the current comparison', aliases: ['pdf', 'report', 'relazione'] },
    { id: 'theme', label: 'Switch light / dark look', desc: 'Also with the sun or moon button at the top right, or Shift+D', aliases: ['dark mode', 'light mode', 'tema scuro', 'tema chiaro', 'notte', 'night'] },
    { id: 'session-report', label: 'Export session provenance', desc: 'JSON with assembly, sample conditions, BAM audit and current DE settings' },
    { id: 'image', label: 'Save image of the view', desc: 'PNG at 3× resolution; plots have their own SVG/PNG buttons' },
    { id: 'genbank', label: 'Save annotation (GenBank)', desc: 'Write all records with your added or edited features to a GenBank file' },
  ];
  function runAnalysis(id: (typeof ANALYSES)[number]['id']) {
    if (id === 'copy-coordinates') {
      void copyLocusCoordinates();
      return;
    }
    if (id === 'check-update') {
      void checkForUpdate(true).then(() => notify(update.status));
      return;
    }
    if (id === 'tour') {
      app.help.open = false;
      app.tour = true;
      return;
    }
    if (id === 'primers') {
      if (app.selected !== null || app.region) {
        if (focusLayout) toggleFocus();
        app.detailOpen = true;
      } else {
        openHelp('primers');
        notify('Select a feature or a region to open the primer tools.');
      }
      return;
    }
    if (id === 'check-primers') {
      if (app.genome) checker.open = true;
      else notify('Open a genome first.');
      return;
    }
    if (id === 'rna-report') {
      void exportRnaReport();
      return;
    }
    if (id === 'theme') return toggleTheme();
    if (id === 'export') return void (tools.exportOpen = true);
    if (id === 'genome-report') return void exportGenomeReport();
    if (id === 'db-search') return void (tools.dbOpen = true);
    if (id === 'coords') return void (tools.coordsOpen = true);
    if (id === 'databases') return void (dbs.open = true);
    if (id === 'undo') return void undoEdit();
    if (id === 'session-report') {
      void exportSessionReport();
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
    if (focusLayout) toggleFocus();
    app.tableOpen = true;
    bottomTab = id;
  }
  async function copyLocusCoordinates() {
    const record = currentRecord();
    if (!record) return;
    const region = app.region?.record === app.record ? app.region : null;
    const value = locusCoordinates(record, region?.start ?? app.start, region?.end ?? app.end);
    if (!value) return;
    try {
      await copyText(value);
      notify(`Coordinates copied: ${value}`);
    } catch {
      notify('Clipboard unavailable. Select and copy the coordinates from the browser view.', 'error');
    }
  }
  function caseBoardAction(action: 'samples' | 'qc' | 'notebook' | 'compare' | 'regulation' | 'save') {
    if (action === 'save') { void saveProject(); return; }
    if (action === 'samples') {
      app.railOpen = true;
      railTab = 'samples';
      return;
    }
    runAnalysis(action);
  }
  function toggleFocus() {
    if (focusLayout) {
      app.railOpen = focusLayout.railOpen;
      app.tableOpen = focusLayout.tableOpen;
      app.detailOpen = focusLayout.detailOpen;
      focusLayout = null;
    } else {
      focusLayout = { railOpen: app.railOpen, tableOpen: app.tableOpen, detailOpen: app.detailOpen };
      app.railOpen = false;
      app.tableOpen = false;
      app.detailOpen = false;
    }
  }

  let warningsOpen = $state(false);
  let windowHeight = $state(window.innerHeight);
  let windowWidth = $state(window.innerWidth);
  /** analysis pane height chosen by the user; 0 = automatic (a third of the window) */
  let tableH = $state(0);
  // keep at least ~180 px for the genome view: the table and the sequence pane give way first
  // window height in layout pixels (the web fallback zooms with CSS, which innerHeight ignores)
  const layoutHeight = $derived(windowHeight / uiZoom.css);
  // below this height the sequence strip moves into the tables as their first tab
  const seqPaneFits = $derived(layoutHeight >= 860 || app.settings.seqStripAlways);
  // viewport units corrected for the CSS zoom of the web fallback (1vh / 1vw in layout pixels)
  $effect(() => {
    document.documentElement.style.setProperty('--vh', `${layoutHeight / 100}px`);
    document.documentElement.style.setProperty('--vw', `${windowWidth / uiZoom.css / 100}px`);
  });
  const maxTableHeight = $derived(Math.max(120, layoutHeight - (seqPaneFits && app.settings.showSeqPane ? 578 : 400)));
  const tableHeight = $derived(Math.max(120, Math.min(tableH || Math.round(Math.max(250, layoutHeight * 0.34)), maxTableHeight)));
  let dragResize: { pointer: number; y: number; height: number } | null = null;
  let railTab = $state<'contigs' | 'samples'>('contigs');
  type BottomTab = 'sequence' | 'features' | 'similar' | 'expression' | 'de' | 'novel' | 'regulation' | 'codons' | 'map' | 'variants' | 'qc' | 'contigs' | 'compare' | 'notebook' | 'case-board';
  let bottomTab = $state<BottomTab>('features');
  const seqInDock = $derived(Boolean(!focusLayout && app.settings.showSeqPane && currentRecord()?.hasSequence && app.tableOpen && !seqPaneFits));
  let tabStrip = $state<HTMLDivElement>();
  let tabsOverflow = $state(false);
  function checkTabs() {
    if (tabStrip) tabsOverflow = tabStrip.scrollWidth > tabStrip.clientWidth + 4;
  }
  function scrollTabs(dir: number) {
    tabStrip?.scrollBy({ left: dir * tabStrip.clientWidth * 0.7, behavior: 'smooth' });
  }
  $effect(() => {
    void windowWidth;
    void app.detailOpen;
    void app.railOpen;
    void seqInDock;
    void tabGroup;
    queueMicrotask(checkTabs);
  });
  let tableMax = $state(false);
  /** tables reduced to their tab bar: clicking a tab opens them again */
  let tableMin = $state(false);
  // low window with the sequence kept under the genome: the tables start as their row of
  // tabs, so that both strands and the letters are visible; a click on a tab opens them
  $effect(() => {
    if (app.settings.seqStripAlways && app.settings.showSeqPane && layoutHeight < 860 && app.genome) untrack(() => (tableMin = true));
  });
  $effect(() => {
    if (!seqInDock && bottomTab === 'sequence') bottomTab = 'features';
  });
  function layoutPreset(p: 'genome' | 'balanced' | 'analysis') {
    tableMax = false;
    app.tableOpen = true;
    app.detailOpen = true;
    if (p === 'genome') {
      app.railOpen = false;
      tableMin = true;
    } else if (p === 'balanced') {
      app.railOpen = true;
      tableMin = false;
      tableH = 0;
    } else {
      app.railOpen = false;
      tableMin = false;
      tableH = maxTableHeight;
    }
  }
  const BOTTOM_TABS: { id: BottomTab; label: string; help: string; tip: string }[] = [
    { id: 'features', label: 'Genes', help: 'features', tip: 'One gene per row with its locus tag and product (function); follows the view; select several to save a FASTA' },
    { id: 'similar', label: 'Similar sequences', help: 'similarity', tip: 'BLAST-like search on this computer: genes similar to the chosen ones in this and the other open genomes' },
    { id: 'expression', label: 'Gene expression', help: 'normalization', tip: 'Reads per gene in each sample, as counts, CPM, TPM or RPKM' },
    { id: 'de', label: 'Differential expression', help: 'differential-expression', tip: 'Which genes change between two conditions' },
    { id: 'novel', label: 'Unannotated transcripts', help: 'unannotated', tip: 'RNA from regions without an annotated gene: small RNAs, antisense RNAs, UTRs' },
    { id: 'map', label: 'Genome map', help: 'genome-map', tip: 'Circular map: genes, GC content and GC skew; genes coloured by fold change' },
    { id: 'codons', label: 'Codons & ORFs', help: 'codon-usage', tip: 'Codon usage (CAI, ENC, GC3), atypical genes, open reading frames missing from the annotation' },
    { id: 'regulation', label: 'Operons & regulation', help: 'operons', tip: 'Predicted operons, promoters, ribosome binding sites, terminators; motif search' },
    { id: 'variants', label: 'Variants', help: 'variants', tip: 'Mutations from a VCF file and their effect on genes' },
    { id: 'qc', label: 'Sample QC', help: 'qc', tip: 'Are the libraries healthy? Do replicates agree?' },
    { id: 'case-board', label: 'Overview', help: 'project-overview', tip: 'Project status, bookmarks and follow-up' },
    { id: 'notebook', label: 'Notebook', help: 'locus-notebook', tip: 'Record observations and follow-up by locus' },
    { id: 'compare', label: 'Compare loci', help: 'locus-compare', tip: 'Two regions on the same base-pair scale' },
    { id: 'contigs', label: 'Contigs', help: 'contigs', tip: 'Length, GC, genes and RNA-seq depth of every contig' },
  ];

  // the tabs in four groups, so that the bar stays short: only the tabs of one group are shown
  const TAB_GROUPS: { id: string; label: string; short: string; tip: string; tabs: BottomTab[] }[] = [
    { id: 'genes', label: 'Genes', short: 'Genes', tip: 'Gene list, bases, genome map, contigs', tabs: ['features', 'sequence', 'map', 'contigs'] },
    { id: 'rna', label: 'RNA-seq', short: 'RNA', tip: 'Expression, differences between conditions, unannotated transcripts, sample quality', tabs: ['expression', 'de', 'novel', 'qc'] },
    { id: 'seq', label: 'Sequence', short: 'Seq', tip: 'Operons, promoters and other signals, codons and ORFs, variants', tabs: ['regulation', 'codons', 'variants'] },
    { id: 'compare', label: 'Compare & notes', short: 'More', tip: 'Similar sequences, two loci side by side, notebook, project overview', tabs: ['similar', 'compare', 'notebook', 'case-board'] },
  ];
  const tabGroup = $derived(TAB_GROUPS.find((g) => g.tabs.includes(bottomTab)) ?? TAB_GROUPS[0]);
  /** the tab last used in each group: going back to a group returns there */
  const lastInGroup: Record<string, BottomTab> = {};
  $effect(() => { lastInGroup[tabGroup.id] = bottomTab; });
  function openGroup(g: (typeof TAB_GROUPS)[number]) {
    const t = lastInGroup[g.id] ?? g.tabs[0];
    bottomTab = t === 'sequence' && !seqInDock ? g.tabs[0] : t;
    tableMin = false;
  }
  const groupTabs = $derived(BOTTOM_TABS.filter((t) => tabGroup.tabs.includes(t.id)));

  const rec = $derived(currentRecord());
  // the side panel opens when there is something to show, so the view gets the width
  const showDetail = $derived(!focusLayout && app.detailOpen && (app.selected !== null || app.region !== null));
  // the colour chips stay in the header only on wide windows; otherwise they live in the Colours menu
  const legendInline = $derived(windowWidth / uiZoom.css >= 1800);
  const legend = $derived(
    (app.genome?.kinds ?? [])
      .filter(([k]) => k !== 'source' && !(k === 'gene' && app.settings.mergeGenes) && !app.settings.hiddenKinds.includes(k))
      .slice(0, 7),
  );

  // welcome page: what GBX does, each tile opens its page of the guide
  const FEATURES = [
    { topic: 'locus-view', title: 'Browse and edit a genome', text: 'Find genes, read bases and proteins, add or correct features, undo.' },
    { topic: 'rnaseq-basics', title: 'Analyse RNA-seq', text: 'Coverage, read counts, differences between conditions with statistics, reports.' },
    { topic: 'primers', title: 'Design and check primers', text: 'For a gene or a region, checked on the whole genome.' },
    { topic: 'db-search', title: 'Compare with known proteins', text: 'Best hit of every gene in a database, or genes shared by two genomes.' },
    { topic: 'operons', title: 'Operons and signals', text: 'Predicted operons, promoters, ribosome binding sites, terminators, motifs.' },
    { topic: 'export', title: 'Export and report', text: 'All genes or proteins as FASTA, tables for Excel, GFF3, PDF reports.' },
  ];
  let wantTour = $state(false);
  let firstTime = $state(false);
  let dbNew = $state(false);
  const dbCount = $derived(Object.values(dbs.files).filter((f) => f.present).length + dbs.list.length);
  onMount(() => {
    try { firstTime = localStorage.getItem('gbx.tourDone') !== '1'; } catch { /* storage unavailable */ }
    dbNew = databasesAreNew();
    void refreshFiles();
  });
  $effect(() => {
    // "Open the example and take the tour": start the tour when the example is on screen
    if (wantTour && app.genome && !openingExample) {
      wantTour = false;
      setTimeout(() => (app.tour = true), 900);
    }
  });

  // guided tour: once, a moment after the first genome is opened on this computer
  const TOUR_KEY = 'gbx.tourDone';
  let tourChecked = false;
  $effect(() => {
    if (!app.genome || tourChecked) return;
    tourChecked = true;
    let done = true;
    try { done = localStorage.getItem(TOUR_KEY) === '1'; } catch { /* storage unavailable */ }
    if (!done) setTimeout(() => (app.tour = true), 1200);
  });
  function endTour() {
    app.tour = false;
    try { localStorage.setItem(TOUR_KEY, '1'); } catch { /* storage unavailable */ }
  }

  // theme
  let systemDark = $state(typeof matchMedia !== 'undefined' && matchMedia('(prefers-color-scheme: dark)').matches);
  const dark = $derived(app.settings.theme === 'dark' || (app.settings.theme === 'system' && systemDark));
  $effect(() => {
    void app.settings.theme;
    document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
  });
  $effect(() => {
    void applyUiScale(app.settings.uiScale ?? 0);
  });

  function canReplaceGenome() {
    if (!app.edits && !app.notesDirty && !app.noteDraft?.body.trim()) return true;
    return window.confirm('This session has unsaved annotation changes or locus notes. Continue and close the current genome?');
  }

  let recent = $state(loadRecent());
  function loaded(g: GenomeInfo, replaceTwin = false) {
    // the same file already open in another tab: go there instead of opening it twice
    // (a project replaces it instead, with the samples and notes it saved)
    const twin = g.path ? tabs.list.find((t) => t.id !== g.id && t.path === g.path) : undefined;
    if (twin && replaceTwin) {
      if (app.genome?.id === twin.id) app.genome = null;
      dropTab(twin.id);
      void closeInEngine(twin.id);
    } else if (twin) {
      void closeInEngine(g.id);
      switchTab(twin.id);
      notify(`${g.name} is already open: showing its tab`);
      return;
    }
    if (app.genome && app.genome.id !== g.id) stashActive();
    addTab(g);
    if (focusLayout) toggleFocus();
    if (g.path) { addRecent(g.path, 'genome'); recent = loadRecent(); }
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
    }).catch((e) => notify(`Cannot read samples: ${e instanceof Error ? e.message : e}`, 'error'));
    const opened = `Opened ${g.name}: ${g.records.length} ${g.records.length === 1 ? 'sequence' : 'sequences'}, ${num(g.featureCount)} features`;
    if (g.warnings.length) {
      // a truncated file or a missing sequence must not go unnoticed
      const serious = g.warnings.some((w) => /no sequence|ends without|truncat|invalid|skipped/i.test(w));
      notify(`${opened}, with ${g.warnings.length} ${g.warnings.length === 1 ? 'warning' : 'warnings'} (see the list)`, serious ? 'error' : 'info', serious ? 9000 : 6000);
      if (serious) warningsOpen = true;
    } else notify(opened);
  }

  async function run(task: () => Promise<GenomeInfo | null>) {
    if (app.busy) return;
    app.busy = true;
    exampleNotice = '';
    try {
      const g = await task();
      // a new genome opens in its own tab: the others stay open
      if (g) loaded(g);
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      const hint = /unrecognised|no records/i.test(msg)
        ? ' GBX opens genomes as GenBank (.gb, .gbk, .gbff), EMBL, GFF3 or FASTA. BAM, VCF, BED and bedGraph files are added after opening a genome.'
        : '';
      notify(`Cannot open the file: ${msg}.${hint}`, 'error', 12000);
    } finally {
      app.busy = false;
    }
  }

  /** Show another open genome, as it was left. */
  function switchTab(id: number) {
    if (app.busy || app.genome?.id === id) return;
    const fresh = !hasSnapshot(id);
    if (!activate(id)) return;
    resetHistory();
    if (fresh) {
      const g = tabs.list.find((t) => t.id === id);
      if (g) setGenome(g);
    }
  }

  /** Close a genome tab (asks first when it has unsaved changes). */
  function closeTab(id: number) {
    if (app.busy) return;
    if (app.genome?.id === id) {
      if (!canReplaceGenome()) return;
      const i = tabs.list.findIndex((t) => t.id === id);
      const next = tabs.list[i + 1] ?? tabs.list[i - 1];
      if (next) switchTab(next.id);
      else {
        resetSamples();
        resetPredictions();
        resetTracks();
        resetHistory();
        app.genome = null;
        app.version++;
      }
    }
    dropTab(id);
    void closeInEngine(id);
  }

  simHooks.switchGenome = (id) => switchTab(id);
  // a similarity search started from a menu: show its panel
  let simSeen = 0;
  $effect(() => {
    const r = sim.request;
    if (r === simSeen) return;
    simSeen = r;
    bottomTab = 'similar';
    app.tableOpen = true;
    tableMin = false;
  });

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
    if (app.busy) return;
    app.busy = true;
    openingExample = true;
    exampleNotice = '';
    try {
      const dir = await exampleDir();
      const sep = dir.includes('\\') && !dir.includes('/') ? '\\' : '/';
      const path = (file: string) => dir.replace(/[\\/]$/, '') + sep + file;
      const names = ['control_1', 'control_2', 'control_3', 'heat_1', 'heat_2', 'heat_3'];
      const bams = names.map((name) => path(`${name}.bam`));
      const available = await Promise.all(bams.map((file) => call<boolean>('file_exists', { path: file })));
      const genome = await openPath(path('example_genome.gbk'));
      loaded(genome);
      if (app.genome?.id !== genome.id) return; // already open in another tab

      if (available.some((exists) => !exists)) {
        exampleNotice = 'The example genome is open. The six demo BAM files are required for the RNA-seq walkthrough.';
        return;
      }

      await addBams(bams);
      railTab = 'samples';
      app.railOpen = true;
      if (rna.samples.length !== bams.length || rna.samples.some((sample) => sample.status === 'failed')) {
        exampleNotice = 'Some example samples could not be loaded. Check the Samples panel before comparing conditions.';
        return;
      }
      app.tableOpen = true;
      bottomTab = 'features';
      tableH = 0;
    } catch (e) {
      exampleNotice = `Cannot open the example: ${e instanceof Error ? e.message : e}`;
    } finally {
      openingExample = false;
      app.busy = false;
    }
  }

  async function openProjectText(text: string, path: string) {
    if (app.busy) return;
    app.busy = true;
    exampleNotice = '';
    try {
      await loadProject(text, path, (g) => {
        loaded(g, true);
        addRecent(path, 'project');
        recent = loadRecent();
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
    if (app.busy) return;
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
    if (e.defaultPrevented || e.isComposing) return;
    const t = e.target as HTMLElement;
    const typing = t && (t.tagName === 'INPUT' || t.tagName === 'SELECT' || t.tagName === 'TEXTAREA');
    const mod = e.metaKey || e.ctrlKey;
    if (commandPalette?.isOpen()) return;
    if (mod && e.key.toLowerCase() === 'k' && app.genome) {
      e.preventDefault();
      void commandPalette?.open();
      return;
    }
    // interface size: Ctrl/⌘ + and − step through the sizes, Ctrl/⌘ 0 back to automatic
    if (mod && (e.key === '+' || e.key === '=' || e.key === '-' || e.key === '0')) {
      e.preventDefault();
      const sizes = UI_SCALES.map(([v]) => v).filter((v) => v > 0);
      const cur = currentUiScale();
      let next = 0;
      if (e.key === '-') next = [...sizes].reverse().find((v) => v < cur - 1e-3) ?? sizes[0];
      else if (e.key !== '0') next = sizes.find((v) => v > cur + 1e-3) ?? sizes[sizes.length - 1];
      app.settings.uiScale = next;
      saveSettings();
      notify(`Interface size: ${next ? `${Math.round(next * 100)}%` : 'automatic'}`);
      return;
    }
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
    if (!typing && !mod && !e.altKey && e.key === 'D') return toggleTheme();
    if (mod && !typing && !e.altKey && app.genome && !document.querySelector('dialog[open]')) {
      const k = e.key.toLowerCase();
      if (k === 'z' || k === 'y') {
        e.preventDefault();
        return void (k === 'y' || e.shiftKey ? redoEdit() : undoEdit());
      }
    }
    if (typing || !app.genome || mod) return;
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
    if (app.busy || isDesktop) return; // handled by the native drag-drop event
    const f = e.dataTransfer?.files?.[0];
    if (!f) return;
    if (isProject(f.name)) f.text().then((t) => openProjectText(t, f.name));
    else if (isTrackFile(f.name) && app.genome) addTrackFiles([...(e.dataTransfer?.files ?? [])].filter((x) => isTrackFile(x.name)));
    else run(() => openFileObject(f));
  }

  function startResize(e: PointerEvent) {
    if (tableMax || e.button !== 0) return;
    const bar = e.currentTarget as HTMLElement;
    bar.focus();
    bar.setPointerCapture(e.pointerId);
    dragResize = { pointer: e.pointerId, y: e.clientY, height: tableHeight };
  }

  function moveResize(e: PointerEvent) {
    if (dragResize?.pointer !== e.pointerId) return;
    tableH = Math.max(120, Math.min(maxTableHeight, dragResize.height + (dragResize.y - e.clientY) / uiZoom.css));
  }

  function stopResize(e: PointerEvent) {
    if (dragResize?.pointer === e.pointerId) dragResize = null;
  }

  function resizeByKey(e: KeyboardEvent) {
    if (tableMax || !['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key === 'Home') tableH = 120;
    else if (e.key === 'End') tableH = maxTableHeight;
    else tableH = Math.max(120, Math.min(maxTableHeight, tableHeight + (e.key === 'ArrowUp' ? 24 : -24)));
  }

  onMount(() => {
    // a few seconds after start, so opening a file is not slowed down
    const updateTimer = setTimeout(() => void checkForUpdate(), 4000);
    const themePreference = window.matchMedia('(prefers-color-scheme: dark)');
    const updateSystemTheme = () => {
      systemDark = themePreference.matches;
      if (app.settings.theme === 'system') document.documentElement.dataset.theme = isDark() ? 'dark' : 'light';
    };
    themePreference.addEventListener('change', updateSystemTheme);
    // a genome may already be open (file passed on the command line)
    call<GenomeInfo[]>('list_genomes')
      .then((list) => {
        if (list.length && !app.genome && !app.busy) for (const g of list) loaded(g);
      })
      .catch(() => {});
    let unlisten: (() => void) | undefined;
    let unlistenOpened: (() => void) | undefined;
    if (isDesktop) {
      import('@tauri-apps/api/event').then(async ({ listen }) => {
        unlistenOpened = await listen<GenomeInfo>('genome-opened', (ev) => {
          if (app.genome?.id === ev.payload.id) return;
          if (app.busy) {
            call('close_genome', { genomeId: ev.payload.id }).catch(() => {});
            return;
          }
          loaded(ev.payload);
        });
      });
      import('@tauri-apps/api/webview').then(async ({ getCurrentWebview }) => {
        unlisten = await getCurrentWebview().onDragDropEvent((ev) => {
          const p = ev.payload;
          if (p.type === 'enter' || p.type === 'over') dragOver = true;
          else if (p.type === 'leave') dragOver = false;
          else if (p.type === 'drop') {
            dragOver = false;
            if (!app.busy && p.paths[0]) {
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
      themePreference.removeEventListener('change', updateSystemTheme);
      clearTimeout(updateTimer);
      unlisten?.();
      unlistenOpened?.();
    };
  });
</script>

{#if app.tour && app.genome}<Tour onclose={endTour} />{/if}
{#if app.genome}<FeatureMenu />{/if}
{#if app.genome && geneTools.primers.length}<BatchPrimers />{/if}
{#if app.genome && checker.open}<CheckPrimers />{/if}
{#if app.genome && tools.exportOpen}<ExportDialog />{/if}
{#if app.genome && tools.dbOpen}<DbSearch />{/if}
{#if app.genome && tools.coordsOpen}<CoordsDialog />{/if}
{#if dbs.open}<Databases />{/if}
{#if app.message && app.messageKind === 'error'}
  <div class="toast-error" role="alert">
    <span>{app.message}</span>
    <button class="icon sm" onclick={() => (app.message = '')} aria-label="Close message">×</button>
  </div>
{/if}
<svelte:window onkeydown={onKey} bind:innerHeight={windowHeight} bind:innerWidth={windowWidth} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class="app"
  style:height="{layoutHeight}px"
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
    {#if app.genome}
    <button class="primary" onclick={openFile} disabled={app.busy}>{app.busy ? 'Opening…' : 'Open file'}</button>
    <button onclick={saveProject} disabled={!app.genome} title="Save project: genome, BAM files, conditions and position (Ctrl+S)">Save project</button>
    {/if}
    <input bind:this={fileInput} type="file" hidden accept={[...GENOME_EXTENSIONS, ...PROJECT_EXTENSIONS, 'bed', 'bedgraph', 'bdg', 'wig', 'vcf', 'gz'].map((e) => '.' + e).join(',')} onchange={onFilePicked} />
    {#if app.genome}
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
    <button class="toggle" onclick={() => runAnalysis('case-board')} title="Project overview">Overview</button>
    <BookmarksMenu />
    <PanelsMenu focus={focusLayout !== null} onfocus={toggleFocus} seqInDock={!seqPaneFits} onpreset={layoutPreset} />
    <button class="toggle" data-tour="analysis" onclick={() => commandPalette?.open()} title="Find an analysis (Ctrl/⌘+K)">Analysis</button>
    <button class="toggle" data-tour="export" onclick={() => (tools.exportOpen = true)} title="Save all genes, all proteins, tables, annotation or the genome report">Export</button>
    <CommandPalette bind:this={commandPalette} commands={ANALYSES} onchoose={(action) => runAnalysis(action.id)} />
    {:else}<div class="spacer"></div>{/if}
    <button class="guide-btn" data-tour="guide" class:on={app.help.open} onclick={() => (app.help.open ? (app.help.open = false) : openHelp(app.help.topic ?? 'getting-started'))} title="Guide: what every panel does and how to read the results (F1)">
      <span aria-hidden="true">?</span> Guide
    </button>
    <button class="icon theme-btn" onclick={toggleTheme} aria-pressed={dark} title={dark ? 'Switch to the light look (Shift+D)' : 'Switch to the dark look (Shift+D)'} aria-label="Dark look">
      {#if dark}
        <svg viewBox="0 0 20 20" aria-hidden="true"><circle cx="10" cy="10" r="3.6" fill="none" stroke="currentColor" stroke-width="1.7" /><path d="M10 1.8v2.4M10 15.8v2.4M1.8 10h2.4M15.8 10h2.4M4.2 4.2l1.7 1.7M14.1 14.1l1.7 1.7M4.2 15.8l1.7-1.7M14.1 5.9l1.7-1.7" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" /></svg>
      {:else}
        <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M16.4 12.3A7 7 0 0 1 7.7 3.6a7 7 0 1 0 8.7 8.7z" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" /></svg>
      {/if}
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
    <div class="workspace">
      {#if exampleNotice}
        <div class="example-notice" role="status">{exampleNotice}
          <button onclick={() => (exampleNotice = '')}>Dismiss</button>
        </div>
      {/if}
      <div class="main" class:no-rail={!app.railOpen} class:no-detail={!showDetail}>
      {#if app.railOpen}
        <div class="rail" data-tour="rail">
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
        style:grid-template-rows={app.tableOpen ? (tableMax ? 'auto 0px 0px 6px 1fr' : tableMin ? 'auto minmax(150px, 1fr) auto 0px auto' : `auto minmax(150px, 1fr) auto 6px ${tableHeight}px`) : 'auto minmax(150px, 1fr) auto'}
      >
        <div class="record-head">
          {#if tabs.list.length > 1}
          <div class="gtabs" role="tablist" aria-label="Open genomes">
            {#each tabs.list as t (t.id)}
              <span class="gtab" class:on={t.id === app.genome?.id}>
                <button role="tab" aria-selected={t.id === app.genome?.id} onclick={() => switchTab(t.id)} title="{t.name}{t.path ? ` — ${t.path}` : ''}: {t.records.length} {t.records.length === 1 ? 'sequence' : 'sequences'}, {num(t.featureCount)} features">{tabLabel(t)}</button>
                <button class="x" onclick={() => closeTab(t.id)} aria-label="Close {t.name}" title="Close this genome (its samples and tracks too)">×</button>
              </span>
            {/each}
            <button class="gadd" onclick={openFile} disabled={app.busy} title="Open another genome in a new tab: switch between genomes without closing them, and search similar genes across them">+ Genome</button>
          </div>
          {/if}
          <div class="title">
            <strong>{rec?.name}</strong>
            <span class="def">{rec?.definition}</span>
            {#if rec && !rec.hasSequence}<span class="nosq" title="This file contains only the annotation: GC content, sequence, translations, primers and the predictions that need the DNA are not available. Open a GenBank file with its ORIGIN section, or a GFF3 with ##FASTA.">annotation only, no DNA sequence</span>{/if}
            {#if app.genome.records.length > 1}
              <span class="recnav">
                <button class="icon sm" onclick={() => stepRecord(-1)} disabled={app.record === 0} title="Previous contig (PageUp)" aria-label="Previous contig">‹</button>
                <span>{app.record + 1}/{app.genome.records.length}</span>
                <button class="icon sm" onclick={() => stepRecord(1)} disabled={app.record === app.genome.records.length - 1} title="Next contig (PageDown)" aria-label="Next contig">›</button>
              </span>
            {/if}
            <span class="legend" aria-label="Colour legend">
              {#if legendInline}
                {#each legend as [k] (k)}<span><i style:background={kindStyle(k).fill}></i>{k}</span>{/each}
                <span><i class="pseudo"></i>pseudo</span>
              {/if}
              <LegendMenu />
              {#if tabs.list.length <= 1}<button class="sm imgbtn" onclick={openFile} disabled={app.busy} title="Open another genome in a new tab: switch between genomes without closing them, and search similar genes across them">+ Genome</button>{/if}
              <span class="tracks-wrap" data-tour="tracks">
                <button class="sm imgbtn" class:on={tracksOpen} onclick={() => (tracksOpen = !tracksOpen)} aria-expanded={tracksOpen} title="Choose what the view shows: GC plots, reading frames, sequence, each BAM track…">Tracks ▾</button>
                {#if tracksOpen}<TracksMenu onclose={() => (tracksOpen = false)} />{/if}
              </span>
              <button class="sm imgbtn" onclick={saveViewImage} title="Save the view, with all its tracks, as a high-resolution PNG image (3× screen resolution)">Save image</button>
              <HelpButton id="locus-view" />
            </span>
          </div>
          <Overview />
        </div>
        <div class="tv" data-tour="view"><TrackView bind:this={track} /></div>
        {#if !focusLayout && app.settings.showSeqPane && rec?.hasSequence && !(app.tableOpen && tableMax) && (seqPaneFits || !app.tableOpen)}<SequencePane />{:else}<div></div>{/if}
        {#if app.tableOpen}
          {#if tableMax || tableMin}
            <div class="splitter"></div>
          {:else}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (a focusable separator is the ARIA window-splitter pattern) -->
            <div class="splitter interactive" role="separator" aria-orientation="horizontal"
              aria-controls="gbx-analysis-pane" aria-label="Resize analysis pane" tabindex="0"
              aria-valuemin={120} aria-valuemax={maxTableHeight} aria-valuenow={Math.round(tableHeight)}
              onpointerdown={startResize} onpointermove={moveResize} onpointerup={stopResize}
              onpointercancel={stopResize} onlostpointercapture={stopResize} onkeydown={resizeByKey}
              title="Drag or use ↑ and ↓ to resize the analysis pane"></div>
          {/if}
          <div class="bottom" id="gbx-analysis-pane">
            <div class="tabs" role="tablist" data-tour="tables">
              <div class="groups" role="group" aria-label="Groups of panels" data-tour="groups">
                {#each TAB_GROUPS as g (g.id)}
                  <button class:on={tabGroup.id === g.id} aria-pressed={tabGroup.id === g.id} onclick={() => openGroup(g)} title={g.tip} aria-label={g.label}><b class="long">{g.label}</b><b class="short">{g.short}</b>{#if g.id === 'rna' && rna.samples.length}<span>{rna.samples.length}</span>{/if}</button>
                {/each}
              </div>
              <div class="scroll-tabs" bind:this={tabStrip} onscroll={checkTabs}>

                {#each groupTabs as t, ti (t.id)}
                  <button role="tab" aria-selected={bottomTab === t.id} class:on={bottomTab === t.id && !tableMin} onclick={() => { bottomTab = t.id; tableMin = false; }} title={t.tip}>
                    {t.label}
                    {#if t.id === 'expression' && rna.samples.length}<span>{rna.samples.length}</span>{/if}
                    {#if t.id === 'contigs'}<span>{app.genome.records.length}</span>{/if}
                  </button>
                  {#if ti === 0 && tabGroup.id === 'genes'}{#if seqInDock}
                  <button role="tab" aria-selected={bottomTab === 'sequence'} class:on={bottomTab === 'sequence' && !tableMin} onclick={() => { bottomTab = 'sequence'; tableMin = false; }} title="Bases and six-frame translation of the region in the view (here because the window is not tall enough for a separate strip)">Sequence</button>
                {/if}{/if}
                {/each}
              </div>
              {#if tabsOverflow}
                <button class="icon sm" onclick={() => scrollTabs(-1)} aria-label="Previous tabs" title="More tabs on the left">‹</button>
                <button class="icon sm" onclick={() => scrollTabs(1)} aria-label="Next tabs" title="More tabs on the right">›</button>
              {/if}
              <HelpButton id={bottomTab === 'sequence' ? 'reading-frames' : (BOTTOM_TABS.find((t) => t.id === bottomTab)?.help ?? 'getting-started')} />
              {#if !tableMax}<button class="icon sm" onclick={() => (tableMin = !tableMin)} title={tableMin ? 'Open the tables again' : 'Reduce the tables to this row of tabs, to give the space to the genome (click any tab to open them again)'} aria-label={tableMin ? 'Open tables' : 'Minimise tables'}>{tableMin ? '▴' : '▁'}</button>{/if}
              {#if !tableMin}<button class="icon sm" onclick={() => (tableMax = !tableMax)} title={tableMax ? 'Restore the view' : 'Enlarge the table to the whole height'} aria-label={tableMax ? 'Restore' : 'Enlarge'}>{tableMax ? '▾' : '⤢'}</button>{/if}
            </div>
            {#if tableMin}<span hidden></span>
            {:else if bottomTab === 'sequence' && seqInDock}<div class="seq-dock"><SequencePane docked /></div>
            {:else if bottomTab === 'features' || bottomTab === 'sequence'}<FeatureTable />
            {:else if bottomTab === 'expression'}<CountsTable />
            {:else if bottomTab === 'de'}<DEPanel />
            {:else if bottomTab === 'novel'}<NovelPanel />
            {:else if bottomTab === 'regulation'}<PredictPanel />
            {:else if bottomTab === 'variants'}<VariantsPanel />
            {:else if bottomTab === 'codons'}<CodonPanel />
            {:else if bottomTab === 'similar'}<SimilarPanel />
            {:else if bottomTab === 'map'}<MapPanel />
            {:else if bottomTab === 'qc'}<SampleQC onSamples={() => { app.railOpen = true; railTab = 'samples'; }} />
            {:else if bottomTab === 'compare'}<LocusCompare />
            {:else if bottomTab === 'notebook'}<LocusNotebook />
            {:else if bottomTab === 'case-board'}<CaseBoard onaction={caseBoardAction} />
            {:else}<ContigTable />{/if}
          </div>
        {/if}
      </div>
      {#if showDetail}<DetailPanel onregulation={() => { bottomTab = 'regulation'; app.tableOpen = true; }}
        onnote={() => { startLocusNote(); bottomTab = 'notebook'; app.tableOpen = true; }} />{/if}
    </div>
    </div>
  {:else}
    <main class="empty">
      <div class="welcome">
        {#if update.available}
          <section class="upd" role="status">
            <div><strong>GBX {update.latest} is available</strong><span>You have {update.current}. Install the new version over this one: settings and projects are kept.</span></div>
            <button class="primary" onclick={() => void openLink(downloadUrl())}>Download GBX {update.latest}</button>
            <button onclick={() => void openLink(update.url)}>What's new</button>
            <button class="icon" onclick={skipThisVersion} aria-label="Not now" title="Hide until a newer version comes out">×</button>
          </section>
        {/if}
        <section class="drop" class:over={dragOver} aria-labelledby="welcome-title">
          <h1 id="welcome-title">Genome Browser X</h1>
          <p>Explore bacterial genomes and RNA-seq data on your computer.</p>
          <div class="startbtns">
            <button class="primary big" onclick={openFile} disabled={app.busy}>{app.busy && !openingExample ? 'Opening…' : 'Open a file'}</button>
            <button class="big" onclick={tryExample} disabled={app.busy}>{openingExample ? 'Loading example…' : 'Try the example'}</button>
          </div>
          <p class="formats">Drop a GenBank, EMBL, GFF3, FASTA or .gbx project here. Compressed genome files (.gz) are supported.</p>
          {#if recent.length}
            <div class="recent">
              <p class="rtitle">Recent</p>
              {#each recent as r (r.path)}
                <div class="rrow">
                  <button class="link" onclick={async () => { try { await openAnyPath(r.path); } catch (e) { notify(`Cannot open ${r.name}: ${e instanceof Error ? e.message : e}. It may have been moved or deleted.`, 'error', 9000); } }} title={r.path}>{r.name}</button>
                  <span class="rkind">{r.kind === 'project' ? 'project' : 'genome'} · {new Date(r.when).toLocaleDateString()}</span>
                  <button class="icon sm" onclick={() => { forgetRecent(r.path); recent = loadRecent(); }} aria-label="Remove {r.name} from the list" title="Remove from the list">×</button>
                </div>
              {/each}
            </div>
          {/if}
          {#if exampleNotice}<p class="example-notice" role="status">{exampleNotice}</p>{/if}
        </section>

        <aside class="onboarding" aria-labelledby="workflow-title">
          <h2 id="workflow-title">{firstTime ? 'First time here? Start with the example' : 'Guided start'}</h2>
          <p class="obtext">The example is a small bacterial genome with six RNA-seq samples (three controls, three after heat). GBX opens it and walks you through the main areas in two minutes.</p>
          <button class="obmain" class:hot={firstTime} onclick={() => { wantTour = true; void tryExample(); }} disabled={app.busy}>
            <strong>{openingExample ? 'Loading the example…' : 'Open the example and take the tour'}</strong><span>Nothing is changed on your computer.</span>
          </button>
          <button onclick={() => openHelp('getting-started')}>
            <strong>Read the guide</strong><span>Every function explained for non-specialists (F1 at any time).</span>
          </button>
        </aside>

        <section class="does" aria-labelledby="does-title">
          <h2 id="does-title">What you can do</h2>
          <div class="tiles">
            {#each FEATURES as f (f.topic)}
              <button onclick={() => openHelp(f.topic)}><strong>{f.title}</strong><span>{f.text}</span></button>
            {/each}
          </div>
        </section>

        <section class="dbcard" class:hot={dbNew} aria-labelledby="dbcard-title">
          <div>
            <h2 id="dbcard-title">Reference databases <span class="opt">optional</span></h2>
            <p>To give a name to the proteins of your genome, or to find its transporters and peptidases, GBX can compare your genes with public databases (Swiss-Prot, TCDB, MEROPS, VFDB, CARD) or with a FASTA file of yours. They are not included: download the ones you need, once, from their official sites. You can come back here at any time to get others or to update them.</p>
            <p class="dbstate">{dbCount ? `${dbCount} ${dbCount === 1 ? 'database is' : 'databases are'} on this computer.` : 'No database on this computer yet.'}</p>
          </div>
          <button class:primary={dbNew} onclick={() => { dbNew = false; dbs.open = true; }}>{dbCount ? 'Get or update databases…' : 'Choose and download databases…'}</button>
        </section>
      </div>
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
      {#if history().undo}<button class="warnbtn" onclick={undoEdit} title="Undo the last annotation change (Ctrl+Z)">Undo</button>{/if}
      {#if history().redo}<button class="warnbtn" onclick={redoEdit} title="Do the undone change again (Ctrl+Y)">Redo</button>{/if}
      {#if app.edits}
        <button class="warnbtn" onclick={exportGenbank} title="The annotation has changes not yet saved">{app.edits} unsaved annotation change{app.edits === 1 ? '' : 's'}: save GenBank</button>
      {/if}
      {#if app.notesDirty}<button class="warnbtn" onclick={saveProject}>Unsaved notes: save project</button>{/if}
      {#if app.genome.warnings.length}
        <button class="warnbtn" onclick={() => (warningsOpen = !warningsOpen)}>{app.genome.warnings.length} warnings</button>
      {/if}
    {:else}
      <span>No file open</span>
    {/if}
    <span class="spacer"></span>
    {#if update.available}
      <span class="updchip" role="status">
        <button class="updbtn" onclick={() => void openLink(downloadUrl())} title="Download the installer of GBX {update.latest}; install it over this version, your settings are kept">New version {update.latest}: download</button>
        <button class="updlink" onclick={() => void openLink(update.url)} title="What changed in GBX {update.latest}">What's new</button>
        <button class="updx" onclick={skipThisVersion} aria-label="Not now" title="Hide until a newer version comes out (Settings → Updates can check again)">×</button>
      </span>
    {/if}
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
    grid-template-rows: auto minmax(0, 1fr) 28px;
    /* the height is set from the window height divided by the interface zoom (100vh is zoomed too by recent Chromium) */
    height: calc(100 * var(--vh, 1vh));
    overflow: hidden;
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    min-height: 54px;
    flex-wrap: wrap;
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
  .top :global(.toggle) {
    color: var(--ink-muted);
  }
  .top :global(.toggle.on) {
    color: var(--ink);
    background: var(--hover);
    border-color: transparent;
  }
  .settings-wrap {
    position: relative;
  }
  .main {
    display: grid;
    --rail-width: clamp(150px, calc(20 * var(--vw, 1vw)), 272px);
    --detail-width: clamp(210px, calc(25 * var(--vw, 1vw)), 350px);
    grid-template-columns: var(--rail-width) minmax(0, 1fr) var(--detail-width);
    min-height: 0;
  }
  .main.no-rail {
    grid-template-columns: minmax(0, 1fr) var(--detail-width);
  }
  .main.no-detail {
    grid-template-columns: var(--rail-width) minmax(0, 1fr);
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
  .gtabs {
    display: flex;
    align-items: flex-end;
    gap: 2px;
    padding: 4px 8px 0;
    background: var(--bg, var(--surface));
    border-bottom: 1px solid var(--line);
    overflow-x: auto;
    scrollbar-width: thin;
  }
  .gtab {
    display: inline-flex;
    align-items: center;
    max-width: 280px;
    border: 1px solid var(--line);
    border-bottom: none;
    border-radius: 7px 7px 0 0;
    background: var(--surface);
    margin-bottom: -1px;
  }
  .gtab.on {
    background: var(--panel);
    border-color: var(--accent);
    box-shadow: inset 0 2px 0 var(--accent);
  }
  .gtab button {
    border: none;
    background: none;
    height: 26px;
    font-size: 12.5px;
    padding: 0 8px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-width: 0;
  }
  .gtab.on button:first-child {
    font-weight: 600;
  }
  .gtab .x {
    padding: 0 7px 0 2px;
    color: var(--ink-muted);
  }
  .gadd {
    height: 24px;
    font-size: 12px;
    padding: 0 9px;
    margin: 0 0 2px 6px;
    white-space: nowrap;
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
    flex: 0 1 auto;
    flex-wrap: wrap;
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
  .seq-dock {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .splitter {
    background: var(--panel);
    border-top: 1px solid var(--line);
  }
  .splitter.interactive { cursor: row-resize; touch-action: none; }
  .splitter.interactive:is(:hover, :focus-visible) {
    background: var(--hover);
  }
  .workspace {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .workspace > .main { flex: 1; }
  .empty {
    display: flex;
    align-items: safe center;
    justify-content: center;
    padding: clamp(16px, calc(5 * var(--vw, 1vw)), 72px);
    overflow: auto;
    background: radial-gradient(ellipse at 18% 0%, var(--selected-bg), var(--track-bg) 65%);
  }
  .welcome {
    display: grid;
    grid-template-columns: minmax(0, 1.55fr) minmax(0, 1fr);
    gap: 20px;
    width: min(100%, 1080px);
    margin: auto;
  }
  .startbtns {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }
  .startbtns button { height: 40px; }
  .onboarding {
    display: grid;
    align-content: center;
    gap: 8px;
    border: 1px solid var(--line);
    background: var(--surface);
    border-radius: 16px;
    padding: clamp(16px, calc(3 * var(--vw, 1vw)), 32px);
  }
  .onboarding h2 { font-size: 15px; margin: 0 0 4px; }
  .onboarding button {
    display: grid;
    gap: 3px;
    height: auto;
    text-align: left;
    white-space: normal;
    padding: 11px 12px;
  }
  .onboarding span { color: var(--ink-muted); line-height: 1.35; }
  .example-notice {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 12px;
    color: var(--warn-ink);
    background: var(--warn-bg);
  }
  @media (max-width: 700px) {
    .welcome { grid-template-columns: minmax(0, 1fr); }
  }
  .welcome > .upd, .welcome > .does, .welcome > .dbcard { grid-column: 1 / -1; }
  /* laptops: everything on the first page fits without scrolling */
  @media (max-height: 860px) {
    .empty { padding-top: 14px; padding-bottom: 14px; align-items: flex-start; }
    .welcome { gap: 10px; }
    .welcome .drop { padding: 18px 28px; }
    .welcome .drop h1 { font-size: 30px; margin: 0 0 4px; }
    .welcome .onboarding { padding: 14px 18px; gap: 6px; }
    .does, .dbcard { padding: 10px 16px; }
    .does h2, .dbcard h2 { margin-bottom: 5px; }
    .does .tiles { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
    .does .tiles button { padding: 6px 10px; }
    /* the databases card stays in sight; the overview of functions follows it */
    .welcome > .dbcard { order: 2; }
    .welcome > .does { order: 3; }
  }
  .upd {
    display: flex; align-items: center; gap: 10px; flex-wrap: wrap;
    padding: 12px 16px; border-radius: 12px;
    border: 1px solid var(--accent); background: var(--selected-bg);
  }
  .upd div { flex: 1; min-width: 220px; display: grid; gap: 2px; }
  .upd strong { font-size: 15px; }
  .upd span { font-size: 12.5px; color: var(--ink-muted); }
  .obtext { margin: 0 0 4px; font-size: 12.5px; line-height: 1.45; color: var(--ink-muted); }
  .onboarding .obmain.hot { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 30%, transparent); }
  .does, .dbcard { border: 1px solid var(--line); background: var(--surface); border-radius: 16px; padding: 16px 20px; }
  .does h2, .dbcard h2 { font-size: 15px; margin: 0 0 8px; }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 250px), 1fr)); gap: 8px; }
  .tiles button { display: grid; gap: 2px; height: auto; text-align: left; padding: 9px 12px; white-space: normal; }
  .tiles span { font-size: 12.5px; color: var(--ink-muted); font-weight: 400; line-height: 1.35; }
  .dbcard { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; }
  .dbcard > div { flex: 1; min-width: 260px; }
  .dbcard p { margin: 0; font-size: 12.5px; line-height: 1.45; color: var(--ink-muted); max-width: 82ch; }
  .dbcard .dbstate { margin-top: 4px; color: var(--ink); }
  .dbcard.hot { border-color: var(--accent); }
  .opt { font-size: 11.5px; font-weight: 400; color: var(--ink-muted); border: 1px solid var(--line); border-radius: 999px; padding: 0 7px; margin-left: 6px; vertical-align: 1px; }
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
  .groups {
    display: flex;
    align-self: center;
    flex: 0 0 auto;
    margin: 0 8px 2px 0;
    border: 1px solid var(--line);
    border-radius: 8px;
    overflow: hidden;
  }
  .tabs .groups button {
    border: 0;
    border-radius: 0;
    margin: 0;
    padding: 3px 10px;
    min-height: 0;
    font-size: 12px;
    font-weight: 600;
    background: var(--panel);
    color: var(--ink-muted);
  }
  .tabs .groups button + button { border-left: 1px solid var(--line); }
  .tabs .groups button.on { background: var(--accent); color: var(--on-accent, #fff); box-shadow: none; }
  .tabs .groups button { height: 24px; }
  .tabs .groups button span { margin-left: 5px; font-weight: 400; }
  .tabs .groups button b { font-weight: 600; }
  .tabs .groups .short { display: none; }
  @media (max-width: 1500px) {
    .tabs .groups .long { display: none; }
    .tabs .groups .short { display: inline; }
    .tabs .groups button { padding: 3px 8px; }
  }
  .scroll-tabs {
    display: flex;
    gap: 2px;
    flex: 1;
    min-width: 0;
    overflow-x: auto;
    scrollbar-width: thin;
  }
  .scroll-tabs button { flex: 0 0 auto; }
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
    display: flex;
    flex-direction: column;
    justify-content: center;
    padding: clamp(22px, calc(5 * var(--vw, 1vw)), 54px);
    border: 1px solid var(--line);
    border-top: 4px solid var(--accent);
    border-radius: 16px;
    background: var(--surface);
  }
  .drop.over {
    outline: 2px dashed var(--accent);
    outline-offset: -7px;
    background: var(--selected-bg);
  }
  .drop h1 {
    font-size: clamp(29px, calc(4 * var(--vw, 1vw)), 48px);
    line-height: 1.08;
    margin: 0 0 12px;
    letter-spacing: -0.035em;
  }
  .drop p {
    color: var(--ink-muted);
    line-height: 1.55;
    margin: 0 0 24px;
    max-width: 45ch;
  }
  .drop .formats { font-size: 12.5px; margin: 16px 0 0; }
  .drop .example-notice { margin: 12px 0 0; color: var(--warn-ink); }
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
  .updchip {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    margin-right: 8px;
  }
  .updbtn,
  .updlink,
  .updx {
    height: 22px;
    padding: 0 8px;
    font-size: 12px;
    border-radius: 6px;
  }
  .updbtn {
    background: var(--accent);
    color: var(--accent-ink, #fff);
    border-color: transparent;
    font-weight: 600;
  }
  .updx {
    padding: 0 6px;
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
    width: min(640px, calc(calc(100 * var(--vw, 1vw)) - 24px));
    max-height: calc(50 * var(--vh, 1vh));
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
  @media (max-width: 1520px) {
    .top {
      gap: 6px;
    }
    .top :global(button) {
      padding-left: 9px;
      padding-right: 9px;
    }
  }
  .toast-error {
    position: fixed;
    top: 64px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 80;
    max-width: min(720px, calc(calc(100 * var(--vw, 1vw)) - 32px));
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 12px 10px 16px;
    border-radius: 10px;
    background: var(--surface);
    border: 1px solid var(--stop, #c0392b);
    border-left-width: 5px;
    box-shadow: 0 12px 32px rgb(0 0 0 / 0.25);
    font-size: 13.5px;
    line-height: 1.45;
  }
  .toast-error span {
    flex: 1;
  }
  .nosq {
    flex: none;
    font-size: 12px;
    padding: 2px 8px;
    border-radius: 10px;
    background: var(--warn-bg, #fff4d6);
    color: var(--warn-ink, #8a5a00);
  }
  .recent {
    margin-top: 18px;
    border-top: 1px solid var(--line);
    padding-top: 12px;
  }
  .rtitle {
    margin: 0 0 6px;
    font-weight: 600;
    font-size: 13px;
  }
  .rrow {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13px;
    padding: 2px 0;
  }
  .rrow .link {
    max-width: 60%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
  }
  .rkind {
    flex: 1;
    color: var(--ink-muted);
    font-size: 12px;
  }
</style>
