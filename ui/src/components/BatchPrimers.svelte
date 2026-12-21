<script lang="ts">
  // qPCR primers for several genes at once: the best pair for each gene (same
  // design and genome-wide specificity check as the Primers box of one gene).
  import { onMount } from 'svelte';
  import { call, copyText, saveXlsx } from '../lib/api';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { geneTools } from '../lib/selection.svelte';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  interface Primer { seq: string; start: number; end: number; tm: number; gc: number; sites: number }
  interface Pair { left: Primer; right: Primer; product: number; productTm: number; amplicons: number; warnings: string[] }
  interface Row { id: number; label: string; gene: string; product: string; record: number; start: number; end: number; pair: Pair | null; error: string | null }

  let dialog: HTMLDialogElement;
  let rows = $state<Row[] | null>(null);
  let busy = $state(true);
  let error = $state('');
  let productMin = $state(70);
  let productMax = $state(200);
  let optTm = $state(60);

  onMount(() => {
    dialog.showModal();
    void run();
  });

  async function run() {
    const g = app.genome;
    if (!g) return;
    busy = true;
    error = '';
    try {
      rows = await call<Row[]>('design_primers_batch', {
        genomeId: g.id,
        ids: geneTools.primers,
        settings: { productMin, productMax, optTm, minTm: optTm - 3, maxTm: optTm + 3 },
      });
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    } finally {
      busy = false;
    }
  }

  const ok = $derived((rows ?? []).filter((r) => r.pair));
  const specific = (p: Pair) => p.amplicons <= 1;

  function show(r: Row) {
    focusFeature({ id: r.id, record: r.record, start: r.start, end: r.end });
    recordPlace();
    app.detailOpen = true;
    dialog.close();
  }

  async function exportXlsx() {
    const headers = ['Locus tag', 'Gene', 'Product', 'Forward primer (5′→3′)', 'Forward Tm (°C)', 'Forward GC %', 'Reverse primer (5′→3′)', 'Reverse Tm (°C)', 'Reverse GC %', 'Amplicon (bp)', 'Amplicon start', 'Amplicon end', 'Products on the genome', 'Warnings / problem'];
    const data = (rows ?? []).map((r) =>
      r.pair
        ? [r.label, r.gene, r.product, r.pair.left.seq, +r.pair.left.tm.toFixed(1), +r.pair.left.gc.toFixed(1), r.pair.right.seq, +r.pair.right.tm.toFixed(1), +r.pair.right.gc.toFixed(1), r.pair.product, r.pair.left.start + 1, r.pair.right.end, r.pair.amplicons, r.pair.warnings.join('; ')]
        : [r.label, r.gene, r.product, null, null, null, null, null, null, null, null, null, null, r.error ?? 'no pair'],
    );
    const base = (app.genome?.name ?? 'genes').replace(/\.[^.]+$/, '');
    if (await saveXlsx(`${base}_qPCR_primers_${data.length}_genes.xlsx`, 'qPCR primers', headers, data)) notify(`Saved the primers of ${num(ok.length)} genes (Excel)`);
  }

  async function copyOrder() {
    // the usual format of an oligo order: name<TAB>sequence
    const lines = ok.flatMap((r) => [`${r.label}_F\t${r.pair!.left.seq}`, `${r.label}_R\t${r.pair!.right.seq}`]);
    await copyText(lines.join('\n'));
    notify(`Copied ${num(lines.length)} primers as name + sequence (paste them into an oligo order form or Excel)`);
  }
</script>

<dialog bind:this={dialog} onclose={() => (geneTools.primers = [])} aria-labelledby="gbx-bp-title">
  <header>
    <h2 id="gbx-bp-title">qPCR primers for {num(geneTools.primers.length)} genes</h2>
    <HelpButton id="primers" />
  </header>
  <p class="hint">The best pair inside each gene, with the same rules as the Primers box of a single gene (18–25 nt, Tm close to the target, GC 40–60 %, no strong hairpins or dimers) and checked against the whole genome: "1 product" means the pair should amplify only this gene. Always check primers in the lab (melting curve, efficiency).</p>
  <div class="opts">
    <label>Amplicon <input type="number" bind:value={productMin} min="50" max="1000" /> – <input type="number" bind:value={productMax} min="60" max="3000" /> bp</label>
    <label>Tm <input type="number" bind:value={optTm} min="50" max="70" step="0.5" /> °C</label>
    <button onclick={run} disabled={busy}>{busy ? 'Designing…' : 'Design again'}</button>
    <span class="sp"></span>
    {#if rows}<span class="dim">{num(ok.length)} of {num(rows.length)} genes have a pair</span>{/if}
  </div>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="tbl" aria-busy={busy}>
    <table>
      <thead>
        <tr><th>Gene</th><th>Forward 5′→3′</th><th>Tm</th><th>Reverse 5′→3′</th><th>Tm</th><th class="r">bp</th><th>Specific</th></tr>
      </thead>
      <tbody>
        {#each rows ?? [] as r (r.id)}
          <tr>
            <td><button class="link" onclick={() => show(r)} title="{r.product} — show the gene and its Primers box">{r.label}{r.gene ? ` ${r.gene}` : ''}</button></td>
            {#if r.pair}
              <td class="mono">{r.pair.left.seq}</td>
              <td class="num">{r.pair.left.tm.toFixed(1)}</td>
              <td class="mono">{r.pair.right.seq}</td>
              <td class="num">{r.pair.right.tm.toFixed(1)}</td>
              <td class="num r">{r.pair.product}</td>
              <td title={r.pair.warnings.join('; ')} class:warn={!specific(r.pair) || r.pair.warnings.length}>{specific(r.pair) ? '1 product' : `${r.pair.amplicons} products`}{r.pair.warnings.length ? ' ⚠' : ''}</td>
            {:else}
              <td colspan="6" class="dim">{r.error ?? 'no pair'}</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if busy && !rows}<p class="dim pad">Designing primers and checking them on the whole genome…</p>{/if}
  </div>
  <footer>
    <button onclick={copyOrder} disabled={!ok.length} title="Copy name and sequence of every primer, one per line, ready for an oligo order">Copy for ordering</button>
    <button onclick={exportXlsx} disabled={!rows?.length}>Save as Excel…</button>
    <span class="sp"></span>
    <button class="primary" onclick={() => dialog.close()}>Close</button>
  </footer>
</dialog>

<style>
  dialog {
    color: var(--ink);
    background: var(--surface);
    width: min(1000px, calc(100 * var(--vw, 1vw) - 28px));
    max-height: min(760px, calc(100 * var(--vh, 1vh) - 28px));
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 16px 54px rgb(22 11 25 / 0.3);
    display: flex;
    flex-direction: column;
  }
  dialog:not([open]) {
    display: none;
  }
  dialog::backdrop {
    background: rgb(26 15 33 / 0.46);
  }
  header,
  .opts,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  header {
    justify-content: space-between;
  }
  h2 {
    font-size: 15px;
    margin: 0;
  }
  .hint {
    margin: 6px 0 8px;
    color: var(--ink-muted);
    font-size: 12.5px;
    line-height: 1.4;
  }
  .opts {
    font-size: 12.5px;
    flex-wrap: wrap;
    margin-bottom: 8px;
  }
  .opts input {
    width: 64px;
  }
  .sp {
    flex: 1;
  }
  .tbl {
    overflow: auto;
    min-height: 120px;
    border: 1px solid var(--line);
    border-radius: 8px;
  }
  table {
    border-collapse: collapse;
    width: 100%;
    font-size: 12.5px;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--panel);
    text-align: left;
    padding: 6px 8px;
    font-weight: 600;
  }
  td {
    padding: 4px 8px;
    border-top: 1px solid var(--line);
    white-space: nowrap;
  }
  .mono {
    font-family: var(--mono, ui-monospace, monospace);
  }
  .num {
    font-variant-numeric: tabular-nums;
  }
  .r {
    text-align: right;
  }
  .warn {
    color: var(--warn, #b26b00);
  }
  .dim {
    color: var(--ink-muted);
  }
  .pad {
    padding: 10px;
  }
  .err {
    color: var(--danger, #b3261e);
  }
  .link {
    border: none;
    background: none;
    padding: 0;
    height: auto;
    color: var(--accent);
    text-decoration: underline;
    cursor: pointer;
  }
  footer {
    margin-top: 10px;
  }
</style>
