<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import PrimerCriteria from './PrimerCriteria.svelte';
  import PrimerDetails from './PrimerDetails.svelte';
  import { call } from '../lib/api';
  import { app, recordPlace, setView } from '../lib/store.svelte';
  import { num } from '../lib/format';
  import { checker, copyOrder, crit, designs, isSpecific, MODES, orderLines, primerSettings, type Pair } from '../lib/primers.svelte';
  import { exportPrimerReport } from '../lib/report.svelte';

  let {
    featureId = null,
    region = null,
    label,
  }: { featureId?: number | null; region?: { record: number; start: number; end: number } | null; label: string } = $props();
  const target = $derived(`${app.genome?.id}:${app.version}:` + (featureId !== null ? `f${featureId}` : region ? `r${region.record}:${region.start}-${region.end}` : ''));

  const found = $derived(designs.byTarget[target]);
  const pairs = $derived(found?.pairs ?? null);
  let busy = $state(false);
  let reporting = $state(false);
  let error = $state('');
  let showSettings = $state(false);
  let open = $state(-1);
  let lastTarget = '';

  $effect(() => {
    if (target !== lastTarget) {
      lastTarget = target;
      error = '';
      open = -1;
      app.primerMarks = null;
    }
  });

  async function design() {
    const g = app.genome;
    if (!g) return;
    const t = target;
    busy = true;
    error = '';
    open = -1;
    try {
      const r = await call<{ record: number; pairs: Pair[] }>('design_primers', {
        genomeId: g.id,
        ...(featureId !== null ? { featureId } : { record: region?.record, start: region?.start, end: region?.end }),
        settings: primerSettings(),
      });
      designs.byTarget[t] = r;
      if (t !== target) return;
      if (!r.pairs.length) { error = 'No pair meets the criteria: allow a wider product size, Tm or GC range.'; showSettings = true; }
      else show(r.pairs[0], false);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function show(p: Pair, zoom = true) {
    app.primerMarks = {
      record: designs.byTarget[target]?.record ?? 0,
      items: [
        { start: p.left.start, end: p.left.end, strand: 1, label: 'F' },
        ...(p.probe ? [{ start: p.probe.start, end: p.probe.end, strand: p.probe.strand, label: 'P' }] : []),
        { start: p.right.start, end: p.right.end, strand: -1, label: 'R' },
      ],
    };
    if (zoom) {
      const pad = Math.max(80, p.product * 0.6);
      setView(p.left.start - pad, p.right.end + pad);
      recordPlace();
    }
  }

  async function report() {
    if (!pairs) return;
    reporting = true;
    try { await exportPrimerReport([{ label, gene: '', product: '', pairs, error: null }]); } finally { reporting = false; }
  }

  const fmt1 = (v: number) => v.toLocaleString('en-US', { maximumFractionDigits: 1, minimumFractionDigits: 1 });
</script>

<section class="primers">
  <h3>
    Primers <HelpButton id="primers" />
    <button class="link" onclick={() => { checker.open = true; }} title="Evaluate primers that you already have on this genome">Check my primers</button>
    <button class="link" onclick={() => (showSettings = !showSettings)} aria-expanded={showSettings}>{showSettings ? 'Hide criteria' : 'Criteria'}</button>
  </h3>
  {#if showSettings}
    <div class="settings"><PrimerCriteria /></div>
  {/if}
  {#if !pairs}
    <button class="go" onclick={design} disabled={busy}>{busy ? 'Searching the whole genome…' : `Design ${MODES.find((m) => m.id === crit.mode)?.label} primers`}</button>
  {/if}
  {#if error}<p class="err">{error}</p>{/if}
  {#if pairs && pairs.length}
    <ol>
      {#each pairs as p, i (p.left.seq + p.right.seq)}
        <li>
          <div class="head">
            <strong>Pair {i + 1}</strong>
            <span>{num(p.product)} bp</span>
            {#if isSpecific(p)}
              <span class="ok" title="A single product is expected on the whole open genome">1 product</span>
            {:else}
              <span class="warn" title="Read the notes below before using this pair">{p.amplicons} products</span>
            {/if}
          </div>
          {#each [{ n: 'F', pr: p.left }, ...(p.probe ? [{ n: 'P', pr: p.probe }] : []), { n: 'R', pr: p.right }] as { n, pr } (n)}
            <div class="primer">
              <span class="dir" title={n === 'F' ? 'Forward' : n === 'R' ? 'Reverse' : 'Probe'}>{n}</span>
              <code>{pr.seq}</code>
              <span class="nums">{pr.seq.length} nt · Tm {fmt1(pr.tm)} · GC {Math.round(pr.gc)}%</span>
            </div>
          {/each}
          <p class="anneal" title="First temperature to try with Taq (3 °C below the lower Tm). High-fidelity polymerases often need a higher one: follow the maker.">Anneal at <b>{p.annealing} °C</b>, gradient {p.annealing - 3}–{p.annealing + 5} °C</p>
          {#each p.warnings as w (w)}<p class="w">{w}</p>{/each}
          <div class="acts">
            <button onclick={() => show(p)}>Show</button>
            <button onclick={() => copyOrder(orderLines(label, p, String(i + 1)))}>Copy</button>
            <button onclick={() => (open = open === i ? -1 : i)} aria-expanded={open === i}>{open === i ? 'Less' : 'Details'}</button>
          </div>
          {#if open === i}
            <PrimerDetails oligos={[{ name: 'Forward', p: p.left }, { name: 'Reverse', p: p.right }, ...(p.probe ? [{ name: 'Probe', p: p.probe }] : [])]} dimer={p.dimer} products={p.products} />
            <p class="anneal">Product: GC {Math.round(p.productGc)}%, Tm {fmt1(p.productTm)} °C. Calculated optimum for annealing (Rychlik 1990): {fmt1(p.annealingOpt)} °C.</p>
          {/if}
        </li>
      {/each}
    </ol>
    <div class="acts">
      <button onclick={report} disabled={reporting}>{reporting ? 'Writing…' : 'PDF report'}</button>
      <button onclick={design} disabled={busy}>{busy ? 'Searching…' : 'Design again'}</button>
    </div>
  {:else if pairs}
    <button class="go" onclick={design} disabled={busy}>{busy ? 'Searching…' : 'Design again'}</button>
  {/if}
</section>

<style>
  .primers {
    margin-top: 16px;
  }
  h3 {
    font-size: 13px;
    margin: 0 0 8px;
    display: flex;
    align-items: baseline;
    justify-content: space-between;
  }
  .link {
    height: auto;
    border: none;
    background: none;
    padding: 0;
    font-size: 12px;
    font-weight: 400;
    color: var(--accent);
  }
  .link:hover:not(:disabled) {
    background: none;
    text-decoration: underline;
  }
  .settings {
    display: grid;
    gap: 6px;
    font-size: 12.5px;
    margin-bottom: 10px;
  }
  .go {
    width: 100%;
  }
  .err {
    font-size: 12.5px;
    color: var(--stop);
  }
  ol {
    list-style: none;
    padding: 0;
    margin: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
  }
  li {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 8px;
    padding: 8px 9px;
    background: var(--surface);
  }
  .head {
    display: flex;
    gap: 8px;
    align-items: baseline;
    font-size: 12px;
    color: var(--ink-muted);
    margin-bottom: 4px;
  }
  .head strong {
    color: var(--ink);
    font-size: 12.5px;
  }
  .ok,
  .warn {
    margin-left: auto;
    font-size: 11.5px;
    font-weight: 700;
    padding: 0 6px;
    border-radius: 9px;
  }
  .ok {
    color: var(--start-codon);
    border: 1px solid var(--start-codon);
  }
  .warn {
    color: var(--warn-ink);
    background: var(--warn-bg);
  }
  .primer {
    display: grid;
    grid-template-columns: 14px 1fr;
    column-gap: 6px;
    margin-top: 4px;
  }
  .dir {
    font-weight: 700;
    font-size: 12px;
    color: var(--ink-muted);
    grid-row: span 2;
  }
  code {
    font-family: var(--mono);
    font-size: 12px;
    word-break: break-all;
    user-select: text;
  }
  .nums {
    font-size: 11.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .w {
    margin: 4px 0 0;
    font-size: 11.5px;
    color: var(--warn-ink);
  }
  .acts {
    display: flex;
    gap: 6px;
    margin-top: 6px;
  }
  .acts button {
    height: 26px;
    font-size: 12px;
  }
  .anneal {
    margin: 6px 0 0;
    font-size: 12px;
  }
</style>
