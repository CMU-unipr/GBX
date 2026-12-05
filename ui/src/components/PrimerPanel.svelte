<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import { call, copyText } from '../lib/api';
  import { app, notify, recordPlace, setView } from '../lib/store.svelte';
  import { num } from '../lib/format';

  let {
    featureId = null,
    region = null,
    label,
  }: { featureId?: number | null; region?: { record: number; start: number; end: number } | null; label: string } = $props();
  const target = $derived(featureId !== null ? `f${featureId}` : region ? `r${region.record}:${region.start}-${region.end}` : '');

  interface Primer {
    seq: string;
    start: number;
    end: number;
    strand: number;
    tm: number;
    gc: number;
    selfAny: number;
    selfEnd: number;
    hairpin: number;
    sites: number;
  }
  interface Pair {
    left: Primer;
    right: Primer;
    product: number;
    productTm: number;
    pairAny: number;
    pairEnd: number;
    amplicons: number;
    penalty: number;
    warnings: string[];
  }

  let pairs = $state<Pair[] | null>(null);
  let record = 0;
  let busy = $state(false);
  let error = $state('');
  let showSettings = $state(false);
  let productMin = $state(70);
  let productMax = $state(200);
  let optTm = $state(60);
  let lastTarget = '';

  $effect(() => {
    if (target !== lastTarget) {
      lastTarget = target;
      pairs = null;
      error = '';
      app.primerMarks = null;
    }
  });

  async function design() {
    const g = app.genome;
    if (!g) return;
    busy = true;
    error = '';
    try {
      const r = await call<{ record: number; pairs: Pair[] }>('design_primers', {
        genomeId: g.id,
        ...(featureId !== null ? { featureId } : { record: region?.record, start: region?.start, end: region?.end }),
        settings: { productMin, productMax, optTm, minTm: optTm - 2, maxTm: optTm + 2, results: 5 },
      });
      record = r.record;
      pairs = r.pairs;
      if (!r.pairs.length) error = 'No pair meets the criteria: try a wider amplicon size or Tm range.';
      else show(r.pairs[0], false);
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  function show(p: Pair, zoom = true) {
    app.primerMarks = {
      record,
      items: [
        { start: p.left.start, end: p.left.end, strand: 1, label: 'F' },
        { start: p.right.start, end: p.right.end, strand: -1, label: 'R' },
      ],
    };
    if (zoom) {
      const pad = Math.max(80, p.product * 0.6);
      setView(p.left.start - pad, p.right.end + pad);
      recordPlace();
    }
  }

  async function copy(p: Pair, i: number) {
    const t = `${label}_qF${i + 1}\t${p.left.seq}\n${label}_qR${i + 1}\t${p.right.seq}\n`;
    try {
      await copyText(t);
      notify('Primer pair copied (name and sequence, tab-separated)');
    } catch {
      notify('Cannot access the clipboard', 'error');
    }
  }

  const fmt1 = (v: number) => v.toLocaleString('en-US', { maximumFractionDigits: 1, minimumFractionDigits: 1 });
</script>

<section class="primers">
  <h3>
    qPCR primers <HelpButton id="primers" />
    <button class="link" onclick={() => (showSettings = !showSettings)} aria-expanded={showSettings}>{showSettings ? 'Hide criteria' : 'Criteria'}</button>
  </h3>
  {#if showSettings}
    <div class="settings">
      <label>Amplicon <input type="number" min="50" max="1000" bind:value={productMin} /> – <input type="number" min="60" max="3000" bind:value={productMax} /> bp</label>
      <label>Optimal Tm <input type="number" min="50" max="70" step="0.5" bind:value={optTm} /> °C (±2)</label>
      <p class="hint">Primers of 18–25 nt, GC 40–60%, G/C at the 3′ end, no long repeats, limited dimers and hairpins. Tm by the nearest-neighbour model (SantaLucia 1998) with 50 mM Na⁺, 1.5 mM Mg²⁺, 0.6 mM dNTP, 50 nM primer.</p>
    </div>
  {/if}
  {#if !pairs}
    <button class="go" onclick={design} disabled={busy}>{busy ? 'Searching…' : featureId !== null ? 'Design primers for this gene' : 'Design primers in this region'}</button>
  {/if}
  {#if error}<p class="err">{error}</p>{/if}
  {#if pairs && pairs.length}
    <ol>
      {#each pairs as p, i (i)}
        <li>
          <div class="head">
            <strong>Pair {i + 1}</strong>
            <span>{num(p.product)} bp · amplicon Tm {fmt1(p.productTm)} °C</span>
            {#if p.amplicons === 1 && !p.warnings.length}
              <span class="ok" title="A single product is expected on the whole open genome">specific</span>
            {:else}
              <span class="warn" title="Read the notes below before using this pair">check</span>
            {/if}
          </div>
          {#each [p.left, p.right] as pr, k (k)}
            <div class="primer">
              <span class="dir">{k === 0 ? 'F' : 'R'}</span>
              <code>{pr.seq}</code>
              <span class="nums">{pr.seq.length} nt · Tm {fmt1(pr.tm)} · GC {Math.round(pr.gc)}%</span>
            </div>
          {/each}
          {#each p.warnings as w (w)}<p class="w">{w}</p>{/each}
          <div class="acts">
            <button onclick={() => show(p)}>Show</button>
            <button onclick={() => copy(p, i)}>Copy</button>
          </div>
        </li>
      {/each}
    </ol>
    <button class="link again" onclick={design} disabled={busy}>Recalculate with the current criteria</button>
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
  .settings input {
    width: 62px;
    height: 26px;
    padding: 0 6px;
    border: 1px solid var(--line);
    border-radius: 5px;
    background: var(--surface);
  }
  .hint {
    margin: 0;
    font-size: 11.5px;
    color: var(--ink-muted);
    line-height: 1.45;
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
    gap: 8px;
  }
  li {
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
  .again {
    margin-top: 8px;
  }
</style>
