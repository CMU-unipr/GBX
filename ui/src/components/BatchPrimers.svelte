<script lang="ts">
  // Primers for several genes at once: the best pair for each gene (same
  // design and genome-wide check as the Primers box of one gene).
  import { onMount } from 'svelte';
  import { call, saveXlsx } from '../lib/api';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { geneTools } from '../lib/selection.svelte';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import PrimerCriteria from './PrimerCriteria.svelte';
  import { copyOrder, crit, MODES, orderLines, place, primerSettings, isSpecific, type Pair } from '../lib/primers.svelte';
  import { exportPrimerReport } from '../lib/report.svelte';

  interface Row { id: number; label: string; gene: string; product: string; record: number; start: number; end: number; pair: Pair | null; error: string | null }
  let reporting = $state(false);
  async function report() {
    reporting = true;
    try { await exportPrimerReport((rows ?? []).map((r) => ({ label: r.label, gene: r.gene, product: r.product, pairs: r.pair ? [r.pair] : [], error: r.error }))); } finally { reporting = false; }
  }

  let dialog: HTMLDialogElement;
  let rows = $state<Row[] | null>(null);
  let busy = $state(true);
  let error = $state('');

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
        settings: primerSettings(1),
      });
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    } finally {
      busy = false;
    }
  }

  const ok = $derived((rows ?? []).filter((r) => r.pair));
  const specific = isSpecific;

  function show(r: Row) {
    focusFeature({ id: r.id, record: r.record, start: r.start, end: r.end });
    recordPlace();
    app.detailOpen = true;
    dialog.close();
  }

  async function exportXlsx() {
    const st = (x: Pair['dimer']) => [x.tm === null ? null : x.dg, x.tm];
    const oligo = (n: string) => [`${n} (5′→3′)`, `${n} Tm (°C)`, `${n} GC %`, `${n} hairpin ΔG`, `${n} hairpin Tm`, `${n} self-dimer ΔG`, `${n} self-dimer Tm`];
    const cells = (p: Pair['left'] | null) => (p ? [p.seq, p.tm, p.gc, ...st(p.hairpin), ...st(p.selfDimer)] : new Array(7).fill(null));
    const probe = (rows ?? []).some((r) => r.pair?.probe);
    const headers = ['Locus tag', 'Gene', 'Product', ...oligo('Forward'), ...oligo('Reverse'), ...(probe ? oligo('Probe') : []), 'Dimer ΔG (kcal/mol)', 'Dimer Tm (°C)', 'Annealing (°C)', 'Amplicon (bp)', 'Position', 'Amplicon GC %', 'Products on the genome', 'Warnings / problem', 'Amplicon sequence'];
    const data = (rows ?? []).map((r) => {
      const p = r.pair;
      if (!p) return [r.label, r.gene, r.product, ...new Array(headers.length - 5).fill(null), r.error ?? 'no pair', null];
      return [r.label, r.gene, r.product, ...cells(p.left), ...cells(p.right), ...(probe ? cells(p.probe) : []), ...st(p.dimer), p.annealing, p.product, place({ record: r.record, start: p.left.start, end: p.right.end }), p.productGc, p.amplicons, p.warnings.join('; '), p.amplicon];
    });
    const order = ok.flatMap((r) => orderLines(r.label, r.pair!).map((l) => l.split('\t')));
    const s = primerSettings(1);
    const base = (app.genome?.name ?? 'genes').replace(/\.[^.]+$/, '');
    if (await saveXlsx(`${base}_primers_${data.length}_genes.xlsx`, 'Primers', headers, data, [['Order', ['Name', 'Sequence'], order], ['Criteria', ['Item', 'Value'], [['Purpose', MODES.find((m) => m.id === crit.mode)?.label ?? ''], ...Object.entries(s).map(([k, v]): [string, string | number] => [k, typeof v === 'number' ? v : String(v)])]]])) notify(`Saved the primers of ${num(ok.length)} genes (Excel)`);
  }
</script>

<dialog bind:this={dialog} onclose={() => (geneTools.primers = [])} aria-labelledby="gbx-bp-title">
  <header>
    <h2 id="gbx-bp-title">Primers for {num(geneTools.primers.length)} genes</h2>
    <HelpButton id="primers" />
  </header>
  <p class="hint">The best pair for each gene, checked on every position of the genome. "1 product" means that the pair should amplify only this gene. Confirm primers in the lab (melting curve, efficiency).</p>
  <div class="opts">
    <PrimerCriteria />
    <button onclick={run} disabled={busy}>{busy ? 'Designing…' : 'Design again'}</button>
    <span class="sp"></span>
    {#if rows}<span class="dim">{num(ok.length)} of {num(rows.length)} genes have a pair</span>{/if}
  </div>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="tbl" aria-busy={busy}>
    <table>
      <thead>
        <tr><th>Gene</th><th>Forward 5′→3′</th><th>Tm</th><th>Reverse 5′→3′</th><th>Tm</th>{#if crit.mode === 'probe'}<th>Probe</th>{/if}<th class="r">bp</th><th>Anneal</th><th>Specific</th></tr>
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
              {#if crit.mode === 'probe'}<td class="mono">{r.pair.probe?.seq ?? ''}</td>{/if}
              <td class="num r">{r.pair.product}</td>
              <td class="num">{r.pair.annealing} °C</td>
              <td title={r.pair.warnings.join('; ')} class:warn={!specific(r.pair) || r.pair.warnings.length}>{specific(r.pair) ? '1 product' : `${r.pair.amplicons} products`}{r.pair.warnings.length ? ' ⚠' : ''}</td>
            {:else}
              <td colspan="8" class="dim">{r.error ?? 'no pair'}</td>
            {/if}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if busy && !rows}<p class="dim pad">Designing primers and checking them on the whole genome…</p>{/if}
  </div>
  <footer>
    <button onclick={() => copyOrder(ok.flatMap((r) => orderLines(r.label, r.pair!)))} disabled={!ok.length} title="Copy name and sequence of every primer, one per line, ready for an oligo order">Copy for ordering</button>
    <button onclick={report} disabled={!ok.length || reporting}>{reporting ? 'Writing…' : 'PDF report'}</button>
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
