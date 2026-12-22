<script lang="ts">
  import { isDesktop, saveText } from '../lib/api';
  import { app, notify } from '../lib/store.svelte';
  import { parseSampleSheet, sampleSheetJson, type SampleSheetRow } from '../lib/sample-sheet';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import {
    rna,
    addBams,
    chooseBams,
    conditionColor,
    conditions,
    libIndex,
    libraryOf,
    loadCounts,
    removeSample,
    rescan,
    type Sample,
  } from '../lib/samples.svelte';

  let pathInput = $state('');
  let fileInput = $state<HTMLInputElement>();
  let sheetRequest = 0;
  let sheet = $state<{ genomeId: number; contents: string; rows: SampleSheetRow[] } | null>(null);
  const currentSheet = $derived(sheet?.genomeId === app.genome?.id ? sheet : null);

  async function exportSheet() {
    try {
      await saveText('GBX_sample_sheet.json', sampleSheetJson(rna.samples), 'json', 'GBX sample sheet');
    } catch (e) {
      notify(`Could not export sample sheet: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }

  async function readSheet(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    sheet = null;
    const id = ++sheetRequest;
    const genomeId = app.genome?.id;
    if (!file || genomeId === undefined) return;
    if (file.size > 20_000_000) {
      notify('Sample sheet exceeds the 20 MB project limit.', 'error');
      return;
    }
    try {
      const contents = await file.text();
      if (app.genome?.id !== genomeId || id !== sheetRequest) return;
      sheet = { genomeId, contents, rows: parseSampleSheet(contents, rna.samples) };
    } catch (e) {
      if (id !== sheetRequest || app.genome?.id !== genomeId) return;
      notify(`Could not read sample sheet: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }

  function applySheet() {
    if (!currentSheet) return;
    try {
      const rows = parseSampleSheet(currentSheet.contents, rna.samples);
      const baseline = new Set(currentSheet.rows.map((row) => row.id));
      if (rows.some((row) => !baseline.has(row.id))) {
        throw new Error('The sample list changed. Reopen this sheet to review it again.');
      }
      const changes = new Map(rows.map((row) => [row.id, row]));
      for (const sample of rna.samples) {
        const replacement = changes.get(sample.id);
        if (!replacement) continue;
        sample.name = replacement.name;
        sample.condition = replacement.condition;
        if (replacement.batch !== undefined) {
          sample.batch = replacement.batch;
          rna.useBatch = true;
        }
      }
      if (rows.length) rna.version++;
      sheet = null;
      notify(`Updated ${rows.length} sample labels. Save the project to keep them.`);
    } catch (e) {
      notify(`Sample sheet was not applied: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }
  let mapq = $state(rna.minMapq);
  let multi = $state(rna.countMultimapping);
  const changed = $derived(mapq !== rna.minMapq || multi !== rna.countMultimapping);

  const detected = $derived.by(() => {
    const libs = new Set(rna.samples.filter((s) => s.result).map((s) => s.result!.inferredLibrary));
    return libs.size === 1 ? [...libs][0] : libs.size > 1 ? 'mixed' : null;
  });

  const LIB_LABEL: Record<string, string> = {
    unstranded: 'unstranded',
    forward: 'stranded forward',
    reverse: 'stranded reverse',
    mixed: 'different between samples',
  };

  function pct(a: number, b: number) {
    return b ? `${((a / b) * 100).toLocaleString('en-US', { maximumFractionDigits: 1 })}%` : '—';
  }

  function qc(s: Sample) {
    const r = s.result!;
    const st = r.stats[libIndex(libraryOf(s))];
    const rrna = r.byKind.find(([k]) => k === 'rRNA')?.[1] ?? 0;
    return { st, rrna, frag: r.fragments };
  }

  async function addFromInput() {
    const paths = pathInput
      .split(/\n|;/)
      .map((p) => p.trim())
      .filter(Boolean);
    if (!paths.length) return;
    pathInput = '';
    await addBams(paths);
  }

  async function onAdd() {
    if (!(await chooseBams())) document.getElementById('bam-path')?.focus();
  }

  function setLibrary(v: string) {
    rna.library = v as typeof rna.library;
    rna.version++;
    loadCounts();
  }

  async function apply() {
    rna.minMapq = mapq;
    rna.countMultimapping = multi;
    await rescan();
  }
</script>

<section class="samples" aria-label="RNA-seq samples">
  <div class="add">
    <div class="addrow"><button class="primary" onclick={onAdd}>Add BAM files</button><HelpButton id="samples" /></div>
    {#if !isDesktop}
      <div class="pathrow">
        <input
          id="bam-path"
          type="text"
          placeholder="Path of the .bam file"
          bind:value={pathInput}
          onkeydown={(e) => e.key === 'Enter' && addFromInput()}
          aria-label="Path of the BAM file"
        />
        <button onclick={addFromInput} disabled={!pathInput.trim()}>Add</button>
      </div>
    {/if}
    {#if rna.addErrors.length}
      <div class="adderr" role="alert">
        <p><b>{rna.addErrors.length === 1 ? 'One file was not added' : `${rna.addErrors.length} files were not added`}</b> <button class="link" onclick={() => (rna.addErrors = [])}>dismiss</button></p>
        <ul>
          {#each rna.addErrors as e (e.file)}<li title={e.detail}><b>{e.file}</b>: {e.message}</li>{/each}
        </ul>
      </div>
    {/if}
    {#if !rna.samples.length}<p class="hint">Each BAM needs its index next to it (.bai or .csi, made by <code>samtools index</code>). BAM references are checked against the assembly by name or accession and length.</p>{/if}
  </div>

  {#if rna.samples.length}
    <details class="sheet">
      <summary>Sample sheet <HelpButton id="sample-sheet" /></summary>
      <p class="hint">Rename all samples and set their conditions in one step: export the list, edit names and conditions in a text editor, then import it. Nothing changes until you press Apply.</p>
      <div class="sheet-actions">
        <button onclick={exportSheet}>Export JSON</button>
        <button onclick={() => fileInput?.click()}>Preview import</button>
        <input type="file" accept=".json,application/json" hidden bind:this={fileInput} onchange={readSheet} />
      </div>
      {#if currentSheet}
        <p>{currentSheet.rows.length} samples in the file. Changing a condition changes the groups compared in Differential expression.</p>
        <ul class="sheet-rows">
          {#each currentSheet.rows as row (row.id)}
            {@const old = rna.samples.find((x) => x.id === row.id)}
            <li><strong>{row.file}</strong>:
              {#if old && old.name === row.name && old.condition === row.condition}<span class="same">no change</span>
              {:else}
                {#if old && old.name !== row.name}name {old.name} → <b>{row.name}</b>{/if}{#if old && old.name !== row.name && old.condition !== row.condition}; {/if}{#if old && old.condition !== row.condition}condition {old.condition} → <b>{row.condition}</b>{/if}
              {/if}
            </li>
          {/each}
        </ul>
        <div class="sheet-actions"><button class="primary" onclick={applySheet} disabled={!currentSheet.rows.length}>Apply labels</button><button onclick={() => (sheet = null)}>Cancel</button></div>
      {/if}
    </details>
    <p class="list-head">Name · condition <HelpButton id="samples" /> · <b>Reads</b> shows single reads <HelpButton id="reads" /></p>
    <ul>
      {#each rna.samples as s (s.id)}
        <li class:expanded={rna.expanded === s.id}>
          <div class="row1">
            <span class="dot" style:background={conditionColor(s.condition)}></span>
            <input class="name" bind:value={s.name} aria-label="Sample name" title="Sample name (click to rename)" />
            <input class="cond" bind:value={s.condition} list="cond-list" onchange={() => rna.version++} aria-label="Condition of {s.name}" title="Condition (group) of this sample, used by Differential expression" />
            <button class="icon x" onclick={() => removeSample(s.id)} aria-label="Remove {s.name}" title="Remove">×</button>
          </div>
          {#if rna.useBatch}
            <label class="batchrow">Batch or pair <input class="batch" bind:value={s.batch} placeholder="for example day1" list="batch-list" aria-label="Batch or pair of {s.name}" title="Samples prepared together, or from the same donor or culture, share the same text" /></label>
          {/if}
          {#if s.status === 'running'}
            <div class="progress" aria-label="Reading the BAM"><span style:width="{Math.max(3, s.progress * 100)}%"></span></div>
            <p class="meta">Reading the BAM… {Math.round(s.progress * 100)}%</p>
          {:else if s.status === 'failed'}
            <p class="meta err">{s.error}</p>
          {:else if s.result}
            {@const q = qc(s)}
            <p class="meta" title="{num(q.frag)} {s.result.paired ? 'read pairs' : 'reads'}, {LIB_LABEL[libraryOf(s)]}; {pct(q.st.assigned, q.frag)} assigned to genes; rRNA {pct(q.rrna, q.st.assigned)} of the assigned reads">
              <span>{num(q.frag)} {s.result.paired ? 'pairs' : 'reads'} · {pct(q.st.assigned, q.frag)} on genes · rRNA {pct(q.rrna, q.st.assigned)}</span>
              <button
                class="reads"
                class:on={rna.expanded === s.id}
                onclick={() => (rna.expanded = rna.expanded === s.id ? null : s.id)}
                title="Show the individual reads of this sample in the view (up to 50 kb)"
              >Reads</button>
            </p>
          {/if}
        </li>
      {/each}
    </ul>
    <label class="check batchline" title="Samples prepared on different days, or paired (the same strain, donor or culture in both conditions)">
      <input type="checkbox" bind:checked={rna.useBatch} />
      Samples come in batches or pairs <HelpButton id="batches" />
    </label>
    <datalist id="batch-list">{#each [...new Set(rna.samples.map((s) => s.batch).filter(Boolean))] as b (b)}<option value={b}></option>{/each}</datalist>
    <datalist id="cond-list">
      {#each conditions() as c (c)}<option value={c}></option>{/each}
    </datalist>

    <fieldset>
      <legend>Library type <HelpButton id="library-types" /></legend>
      <select value={rna.library} onchange={(e) => setLibrary((e.target as HTMLSelectElement).value)}>
        <option value="auto">Automatic{detected ? ` (detected: ${LIB_LABEL[detected]})` : ''}</option>
        <option value="unstranded">Unstranded</option>
        <option value="forward">Stranded forward (read 1 on the gene strand)</option>
        <option value="reverse">Stranded reverse (dUTP, TruSeq)</option>
      </select>
      <label class="check">
        <input type="checkbox" bind:checked={rna.normalize} onchange={() => rna.version++} />
        Normalise coverage by sequencing depth (per million reads) <HelpButton id="coverage" />
      </label>
      <label class="check" title="Fewer, easier tracks: the replicates of each condition are averaged">
        <input type="checkbox" bind:checked={rna.groupTracks} />
        One track per condition (mean of replicates)
      </label>
      <label class="check">
        <input type="checkbox" checked={rna.scale === 'log'} onchange={(e) => (rna.scale = (e.target as HTMLInputElement).checked ? 'log' : 'linear')} />
        Logarithmic coverage scale
      </label>
    </fieldset>

    <fieldset>
      <legend>Counting filters <HelpButton id="counting" /></legend>
      <label class="inline">
        Minimum MAPQ
        <input type="number" min="0" max="60" bind:value={mapq} />
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={multi} />
        Also count multi-mapping reads (NH &gt; 1)
      </label>
      <button onclick={apply} disabled={!changed}>Apply and re-read the BAM files</button>
      <p class="hint">Same rules as featureCounts: a read counts when it overlaps exactly one gene; a read pair counts once.</p>
    </fieldset>
  {:else}
    <p class="empty">Add one or more BAM files aligned to this genome to see coverage, reads and counts per gene. Give each sample its condition (for example control, heat) to compare them. One sample per condition shows fold changes; three per condition allow a statistical test.</p>
  {/if}
</section>

<style>
  .batchrow { display: flex; gap: 6px; align-items: center; font-size: 12px; margin: 5px 0 2px 16px; color: var(--ink-muted); }
  .batch { flex: 1; min-width: 0; height: 24px; padding: 0 6px; border: 1px solid var(--line); border-radius: 5px; background: var(--surface); color: var(--ink); }
  .batchline { margin-top: 8px; }
  .samples {
    padding: 10px 10px 16px;
    overflow-x: hidden;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }
  .sheet { margin-block: 8px; padding: 6px; border: 1px solid var(--line); border-radius: 6px; }
  .sheet summary { cursor: pointer; font-weight: 600; }
  .sheet-actions { display: flex; flex-wrap: wrap; gap: 5px; }
  .sheet-rows { max-height: 150px; overflow: auto; overflow-wrap: anywhere; }
  .add {
    display: grid;
    gap: 8px;
  }
  .addrow {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .addrow .primary {
    flex: 1;
  }
  .pathrow {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px;
  }
  .pathrow input {
    width: 100%;
    min-width: 0;
  }
  .hint,
  .empty {
    font-size: 12px;
    color: var(--ink-muted);
    line-height: 1.45;
    margin: 2px 0 0;
  }
  .empty {
    margin-top: 14px;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 12px 0 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  li {
    min-width: 0;
    overflow: hidden;
    padding: 5px 6px 6px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  li.expanded {
    border-color: var(--accent);
  }
  .row1 {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex: none;
  }
  .name {
    flex: 1;
    width: 100%;
    min-width: 0;
    height: 26px;
    border-color: transparent;
    background: transparent;
    font-weight: 700;
    padding: 0 4px;
  }
  .name:hover,
  .name:focus {
    border-color: var(--line);
    background: var(--surface);
  }
  .x {
    width: 24px;
    height: 24px;
    border: none;
    color: var(--ink-muted);
  }
  .cond {
    flex: 0 1 38%;
    width: 38%;
    min-width: 0;
    height: 26px;
    font-size: 12.5px;
  }
  .list-head {
    margin: 10px 2px 4px;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .reads {
    height: 26px;
    font-size: 12px;
    padding: 0 8px;
  }
  .reads.on {
    background: var(--selected-bg);
    border-color: var(--accent);
  }
  .progress {
    height: 4px;
    border-radius: 2px;
    background: var(--line);
    margin-top: 8px;
    overflow: hidden;
  }
  .progress span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  p.meta:has(.reads) {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-left: 16px;
  }
  p.meta:has(.reads) span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .reads {
    height: 22px !important;
    padding: 0 7px !important;
    font-size: 11.5px !important;
  }
  .meta {
    overflow-wrap: anywhere;
    margin: 3px 0 0;
    font-size: 11.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .meta.err {
    color: var(--stop);
  }
  fieldset {
    border: none;
    padding: 0;
    margin: 16px 0 0;
    display: grid;
    gap: 8px;
  }
  legend {
    font-weight: 700;
    font-size: 12.5px;
    margin-bottom: 6px;
    padding: 0;
  }
  .check {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    font-size: 12.5px;
    line-height: 1.35;
  }
  .check input {
    margin-top: 1px;
  }
  .inline {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12.5px;
  }
  .inline input {
    width: 70px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface);
  }
  select {
    width: 100%;
  }
  .same { color: var(--ink-muted); }
  .adderr {
    margin-top: 8px;
    padding: 8px 10px;
    border-radius: 8px;
    border: 1px solid var(--stop, #c0392b);
    border-left-width: 4px;
    background: var(--surface);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .adderr p {
    margin: 0 0 4px;
    display: flex;
    justify-content: space-between;
  }
  .adderr ul {
    margin: 0;
    padding-left: 16px;
  }
  .adderr li {
    margin-bottom: 4px;
  }
</style>
