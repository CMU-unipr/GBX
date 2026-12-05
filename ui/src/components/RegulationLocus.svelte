<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import PanelEmpty from './PanelEmpty.svelte';
  import { app, notify, recordPlace, selectRegion, setView, showRecord } from '../lib/store.svelte';
  import { addTrackFiles } from '../lib/tracks.svelte';
  import { saveText } from '../lib/api';
  import { dec, num } from '../lib/format';
  import { pred, currentPredictions } from '../lib/predict.svelte';
  import { EVIDENCE_KINDS, evidenceBed, evidenceTsv, mergeRegulatoryEvidence, parseRegulatoryEvidence } from '../lib/regulation';

  let input: HTMLInputElement;
  let filter = $state('');
  let kind = $state('all');
  let evidenceFilter = $state<'all' | 'imported' | 'experimental'>('all');
  let scope = $state<'view' | 'assembly'>('view');
  let message = $state('');
  let importing = $state(false);
  let addingTrack = $state(false);
  let page = $state(0);
  const PAGE_SIZE = 50;

  interface Row {
    record: number;
    start: number;
    end: number;
    strand: string;
    kind: string;
    label: string;
    status: string;
    imported?: boolean;
    detail: string;
    source: string;
    factor?: string;
    statistics?: string;
  }

  const strand = (value: number) => value > 0 ? '+' : value < 0 ? '-' : '.';
  const position = (r: Row) => `${app.genome?.records[r.record]?.name ?? r.record}:${num(r.start + 1)}${r.end === r.start + 1 ? '' : `–${num(r.end)}`}`;

  const rows = $derived.by(() => {
    const d = currentPredictions();
    const items: Row[] = [];
    if (d) {
      for (const p of d.promoters) {
        items.push({
          record: p.record, start: Math.min(p.box10, p.box35), end: Math.max(p.box10, p.box35) + 6,
          strand: strand(p.strand), kind: 'promoter', label: d.genes[p.gene].label,
          status: 'Sequence candidate', source: 'GBX σ70 rule',
          detail: `−35 ${p.seq35}, −10 ${p.seq10}, score ${dec(p.score, 1)}. TSS unassigned.`,
        });
      }
      for (const r of d.rbs) {
        if (r.strength === 'none') continue;
        const gene = d.genes[r.gene];
        items.push({
          record: gene.record, start: r.start, end: r.end, strand: strand(gene.strand),
          kind: 'RBS', label: gene.label, status: 'Sequence candidate', source: 'GBX Shine–Dalgarno rule',
          detail: `${r.site} · ${r.score}/6 matches · ${r.spacing} bp to the CDS start`,
        });
      }
      for (const t of d.terminators) {
        items.push({
          record: t.record, start: t.start, end: t.end, strand: strand(t.strand), kind: 'terminator',
          label: d.genes[t.gene].label, status: 'Sequence candidate', source: 'GBX intrinsic terminator rule',
          detail: `Hairpin stem ${t.stem} bp · estimated ΔG ${dec(t.dg, 1)} kcal/mol`,
        });
      }
      for (const o of d.operons) {
        items.push({
          record: o.record, start: o.start, end: o.end, strand: strand(o.strand), kind: 'operon',
          label: o.genes.map((g) => d.genes[g].label).join(' → '), status: 'Operon candidate',
          source: o.evidence === 'rna-seq' ? 'GBX distance and coverage' : 'GBX distance rule',
          detail: `${o.genes.length} genes`,
        });
      }
    }
    for (const item of pred.evidence) {
      const statistics = [
        item.score === null ? '' : `score ${item.score}`,
        item.pValue === null ? '' : `p ${item.pValue}`,
        item.qValue === null ? '' : `q ${item.qValue}`,
      ].filter(Boolean).join(' · ');
      items.push({
        ...item, detail: item.method, statistics, imported: true,
        status: item.status === 'experimental' ? 'Reported experimental' : 'Imported candidate',
      });
    }
    return items.sort((a, b) => a.record - b.record || a.start - b.start);
  });

  const matching = $derived.by(() => {
    const q = filter.trim().toLowerCase();
    return rows.filter((row) =>
      (scope === 'assembly' || (row.record === app.record && row.start < app.end && row.end > app.start)) &&
      (kind === 'all' || row.kind === kind) &&
      (evidenceFilter === 'all' || (evidenceFilter === 'imported' && row.imported) ||
        (evidenceFilter === 'experimental' && row.status === 'Reported experimental')) &&
      (!q || [row.label, row.source, row.detail, row.status, row.factor ?? ''].some((value) => value.toLowerCase().includes(q))),
    );
  });
  const lastPage = $derived(Math.max(0, Math.ceil(matching.length / PAGE_SIZE) - 1));
  const activePage = $derived(Math.min(page, lastPage));
  const visible = $derived(matching.slice(activePage * PAGE_SIZE, (activePage + 1) * PAGE_SIZE));

  async function importEvidence(event: Event) {
    const field = event.currentTarget as HTMLInputElement;
    const file = field.files?.[0];
    field.value = '';
    const genome = app.genome;
    if (!file || !genome || importing) return;
    importing = true;
    message = '';
    try {
      if (file.size > 10 * 1024 * 1024) throw new Error('Choose a TSV up to 10 MiB.');
      const text = await file.text();
      if (app.genome?.id !== genome.id) return;
      const evidence = parseRegulatoryEvidence(text, genome.records);
      const before = pred.evidence.length;
      pred.evidence = mergeRegulatoryEvidence(pred.evidence, evidence);
      message = `Added ${num(pred.evidence.length - before)} of ${num(evidence.length)} rows. Identical rows are shown once.`;
    } catch (e) {
      if (app.genome?.id === genome.id) message = e instanceof Error ? e.message : String(e);
    } finally {
      importing = false;
    }
  }

  async function exportEvidence(format: 'template' | 'tsv' | 'bed') {
    const bed = format === 'bed';
    const name = format === 'template' ? 'GBX_regulatory_evidence_template.tsv' : `GBX_regulatory_evidence.${format}`;
    const content = bed ? evidenceBed(pred.evidence) : evidenceTsv(format === 'template' ? [] : pred.evidence);
    try {
      await saveText(name, content, bed ? 'bed' : 'tsv', bed ? 'BED' : 'TSV');
    } catch (e) {
      notify(`Could not export evidence: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }

  async function addEvidenceTrack() {
    addingTrack = true;
    try {
      await addTrackFiles([new File([evidenceBed(pred.evidence)], 'GBX regulatory evidence.bed', { type: 'text/plain' })]);
    } finally {
      addingTrack = false;
    }
  }

  function go(row: Row) {
    const pad = Math.max(100, Math.round((row.end - row.start) * 0.3));
    if (app.record !== row.record) showRecord(row.record, Math.max(0, row.start - pad), row.end + pad);
    else setView(row.start - pad, row.end + pad);
    selectRegion(row.start, row.end);
    app.lensCenter = Math.floor((row.start + row.end) / 2);
    recordPlace();
  }
</script>

<section class="locus" aria-label="Regulatory evidence for the locus">
  <div class="head">
    <div>
      <h3>Regulatory evidence <HelpButton id="regulatory-evidence" label="How to read this" /></h3>
      <p>Everything known about the regulation of the region on screen, in one list: GBX's own sequence predictions (operons, σ70 promoters, ribosome binding sites, terminators: labelled <i>candidate</i>) and the experimental observations you import (TSS, ChIP-seq peaks, binding sites: labelled with the evidence given in your file). A binding site or peak near a gene does not prove that it regulates that gene, nor whether it activates or represses it. Use the tabs above for each prediction method: <HelpButton id="operons" label="operons" /> <HelpButton id="promoters" label="promoters" /> <HelpButton id="rbs" label="RBS" /> <HelpButton id="terminators" label="terminators" /></p>
    </div>
    <div class="actions">
      <input bind:this={input} type="file" accept=".tsv,text/tab-separated-values" hidden onchange={importEvidence} />
      {#if rows.length || pred.busy}
        <button class="primary" onclick={() => input.click()} disabled={importing}>{importing ? 'Reading…' : 'Import evidence TSV'}</button>
        <button onclick={() => exportEvidence('template')}>TSV template</button>
        <button onclick={() => exportEvidence('tsv')} disabled={!pred.evidence.length}>Save imported TSV</button>
        <button onclick={addEvidenceTrack} disabled={!pred.evidence.length || addingTrack}>Show as track</button>
        <button onclick={() => exportEvidence('bed')} disabled={!pred.evidence.length} title="Open the exported BED with GBX Tracks to draw imported sites on the canvas">Export track BED</button>
      {/if}
    </div>
  </div>
  <div class="controls">
    <label>Scope <select bind:value={scope} onchange={() => (page = 0)}><option value="view">Visible locus</option><option value="assembly">Whole assembly</option></select></label>
    <label>Element <select bind:value={kind} onchange={() => (page = 0)}><option value="all">All elements</option>{#each [...EVIDENCE_KINDS, 'operon'] as item (item)}<option value={item}>{item}</option>{/each}</select></label>
    <label>Evidence <select bind:value={evidenceFilter} onchange={() => (page = 0)}><option value="all">All evidence</option><option value="imported">Imported only</option><option value="experimental">Reported experimental</option></select></label>
    <input type="search" aria-label="Search regulatory evidence" placeholder="Gene, factor or source" bind:value={filter} oninput={() => (page = 0)} />
    <span class="count">{num(matching.length)} matches · {num(pred.evidence.length)} imported</span>
  </div>
  {#if message}<p class="notice" role="status">{message}</p>{/if}
  {#if !rows.length && !pred.busy}
    <PanelEmpty panel="regulation" title="Inspect regulatory evidence"
      description="Bring in experimental observations from papers or your own data (transcription start sites, ChIP-seq peaks, binding sites of a regulator) as a TSV file with coordinates, method and source. GBX shows them next to its own sequence predictions and the RNA-seq coverage, always labelled as imported evidence or as candidate, so the two are never confused. Download the template to see the format.">
      {#snippet actions()}
        <button class="primary" onclick={() => input.click()} disabled={importing}>Import evidence TSV</button>
        <button onclick={() => exportEvidence('template')}>TSV template</button>
      {/snippet}
    </PanelEmpty>
  {:else if !visible.length}
    <p class="notice">No matching elements. Move to another locus, adjust the filters or import a TSV for this assembly.</p>
  {:else}
    <div class="results">
      <table>
        <thead><tr><th>Element / gene</th><th>Location</th><th>Evidence</th><th>Method / source</th></tr></thead>
        <tbody>
          {#each visible as row}
            <tr>
              <td><span class="type">{row.kind}</span><strong>{row.label}</strong>{#if row.factor}<small>{row.factor}</small>{/if}</td>
              <td><button class="location" onclick={() => go(row)}>{position(row)} ({row.strand})</button></td>
              <td><span class="badge" class:reported={row.status === 'Reported experimental'}>{row.status}</span></td>
              <td><span class="method">{row.detail}</span><small>{row.source}</small>{#if row.statistics}<small>{row.statistics}</small>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
    {#if lastPage > 0}
      <div class="pager">
        <button onclick={() => (page = activePage - 1)} disabled={activePage === 0}>Previous</button>
        <span>Page {activePage + 1} of {lastPage + 1}</span>
        <button onclick={() => (page = activePage + 1)} disabled={activePage === lastPage}>Next</button>
      </div>
    {/if}
  {/if}
  <p class="foot">Save the .gbx project to keep imported rows with this assembly. Export TSV to reuse them elsewhere. Show as track adds a snapshot of the imported rows. Import checks record names, lengths and coordinates. Use data aligned to this exact assembly.</p>
</section>

<style>
  .locus { display: grid; gap: 12px; padding: 14px; }
  .head { display: flex; flex-wrap: wrap; align-items: start; justify-content: space-between; gap: 12px; }
  h3 { margin: 0 0 5px; font-size: 16px; }
  p { margin: 0; color: var(--ink-muted); line-height: 1.45; }
  .head p { max-width: 72ch; }
  .actions, .controls, .pager { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
  .controls { padding: 8px; background: var(--panel); border: 1px solid var(--line); border-radius: 8px; }
  label { display: inline-flex; gap: 5px; align-items: center; color: var(--ink-muted); }
  .count { margin-left: auto; color: var(--ink-muted); }
  .notice { padding: 8px 10px; background: var(--panel); border-left: 3px solid var(--accent); }
  .results { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: 13px; }
  th, td { padding: 7px 9px; text-align: left; vertical-align: middle; border-bottom: 1px solid var(--line); }
  th { background: var(--panel); color: var(--ink-muted); }
  .type { display: block; color: var(--ink-muted); font-size: 11.5px; }
  .location { font-family: var(--mono); max-width: 100%; }
  .method, small { display: block; overflow-wrap: anywhere; }
  small, .foot { color: var(--ink-muted); }
  .badge { display: inline-block; font-size: 11.5px; border: 1px solid var(--line); border-radius: 12px; padding: 2px 6px; white-space: nowrap; }
  .badge.reported { background: var(--selected-bg); }
  .pager { justify-content: end; }
  .foot { font-size: 12px; }
</style>
