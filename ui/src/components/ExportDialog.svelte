<script lang="ts">
  // One place for every whole-genome output: sequences, tables, annotation, report.
  import { onMount } from 'svelte';
  import { app } from '../lib/store.svelte';
  import { tools, exportSet, type SetKind } from '../lib/tools.svelte';
  import { saveTable } from '../lib/selection.svelte';
  import { exportGenbank } from '../lib/edit';
  import { exportGenomeReport } from '../lib/report.svelte';
  import { call } from '../lib/api';
  import HelpButton from './HelpButton.svelte';

  let dialog: HTMLDialogElement;
  let upstream = $state(300);
  let minIgr = $state(1);
  let busy = $state('');
  onMount(() => dialog.showModal());
  const hasSeq = $derived(!!app.genome?.records.some((r) => r.hasSequence !== false));

  async function run(id: string, f: () => Promise<unknown> | void) {
    busy = id;
    try { await f(); } finally { busy = ''; }
  }
  async function table() {
    const g = app.genome!;
    const rows = await call<{ id: number; kind: string; hasChild: boolean }[]>('list_features', { genomeId: g.id });
    const ids = rows.filter((f) => !f.hasChild && f.kind !== 'regulatory' && f.kind !== 'misc_feature' && f.kind !== 'repeat_region').map((f) => f.id);
    if (ids.length) await saveTable(ids, 'xlsx');
  }
  const set = (what: SetKind, o = {}) => run(what, () => exportSet(what, o));
</script>

<dialog bind:this={dialog} onclose={() => (tools.exportOpen = false)} aria-labelledby="gbx-ex-title">
  <header>
    <h2 id="gbx-ex-title">Export from {app.genome?.name}</h2>
    <HelpButton id="export" />
  </header>
  <p class="hint">Each button saves one file with the whole genome. To save only some genes, tick them in the Gene list and use its buttons.</p>

  <h3>Sequences (FASTA)</h3>
  <div class="grid">
    <button onclick={() => set('genes')} disabled={!hasSeq || !!busy}><b>All genes, DNA</b><span>Protein-coding and RNA genes, one entry each</span></button>
    <button onclick={() => set('cds')} disabled={!hasSeq || !!busy}><b>All coding sequences, DNA</b><span>Only protein-coding genes (CDS)</span></button>
    <button onclick={() => set('proteins')} disabled={!hasSeq || !!busy}><b>All proteins</b><span>Amino acids of every CDS; pseudogenes are left out</span></button>
    <div class="row">
      <button onclick={() => set('upstream', { length: upstream })} disabled={!hasSeq || !!busy}><b>Regions before each gene</b><span>Where promoters and binding sites are; stops at the previous gene</span></button>
      <label>up to <input type="number" min="20" max="2000" step="10" bind:value={upstream} /> bp</label>
    </div>
    <div class="row">
      <button onclick={() => set('intergenic', { minLength: minIgr })} disabled={!hasSeq || !!busy}><b>Regions between genes</b><span>Every stretch with no annotated gene</span></button>
      <label>at least <input type="number" min="1" max="5000" bind:value={minIgr} /> bp</label>
    </div>
  </div>

  <h3>Annotation and tables</h3>
  <div class="grid">
    <button onclick={() => run('table', table)} disabled={!!busy}><b>Gene table (Excel)</b><span>Locus tag, gene, product, position, length, DNA and protein</span></button>
    <button onclick={() => run('gb', exportGenbank)} disabled={!!busy}><b>Annotation, GenBank</b><span>With the features you added or changed</span></button>
    <button onclick={() => set('gff3')} disabled={!!busy}><b>Annotation, GFF3</b><span>For other tools (IGV, JBrowse, featureCounts); sequence included</span></button>
    <button onclick={() => run('rep', exportGenomeReport)} disabled={!!busy}><b>Genome report (PDF)</b><span>Size, GC, genes by type, coding density, codon use, map</span></button>
  </div>
  {#if !hasSeq}<p class="hint">This file has no DNA sequence: only tables and annotation can be saved.</p>{/if}
  <footer>
    <span class="sp">{busy ? 'Working…' : ''}</span>
    <button class="primary" onclick={() => dialog.close()}>Close</button>
  </footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(720px, calc(100 * var(--vw, 1vw) - 28px)); max-height: calc(100 * var(--vh, 1vh) - 28px); padding: 14px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); overflow: auto; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, footer, .row { display: flex; align-items: center; gap: 8px; }
  header { justify-content: space-between; }
  h2 { font-size: 15px; margin: 0; }
  h3 { font-size: 12.5px; margin: 12px 0 6px; color: var(--ink-muted); font-weight: 600; }
  .hint { margin: 6px 0 0; color: var(--ink-muted); font-size: 12.5px; line-height: 1.4; }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  .grid > button, .row > button { display: flex; flex-direction: column; align-items: flex-start; gap: 2px; text-align: left; padding: 8px 10px; min-height: 52px; }
  .row { grid-column: 1 / -1; }
  .row > button { flex: 1; }
  .grid span { font-size: 12px; color: var(--ink-muted); font-weight: 400; }
  label { font-size: 12.5px; white-space: nowrap; }
  input { width: 70px; }
  footer { margin-top: 12px; }
  .sp { flex: 1; font-size: 12.5px; color: var(--ink-muted); }
  @media (max-width: 560px) { .grid { grid-template-columns: 1fr; } }
</style>
