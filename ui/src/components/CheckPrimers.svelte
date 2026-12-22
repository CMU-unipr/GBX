<script lang="ts">
  // Evaluate primers that the user already has: Tm, structures, sites and products on this genome.
  import { onMount } from 'svelte';
  import { call } from '../lib/api';
  import { app } from '../lib/store.svelte';
  import { checker, crit, primerSettings, dgText, place, type Check } from '../lib/primers.svelte';
  import { exportCheckReport } from '../lib/report.svelte';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import PrimerCriteria from './PrimerCriteria.svelte';
  import PrimerDetails from './PrimerDetails.svelte';

  let dialog: HTMLDialogElement;
  let r = $state<Check | null>(null);
  let busy = $state(false);
  let error = $state('');
  onMount(() => dialog.showModal());

  async function run() {
    const g = app.genome;
    if (!g) return;
    busy = true;
    error = '';
    r = null;
    try {
      const s = primerSettings();
      r = await call<Check>('check_primers', { genomeId: g.id, oligos: [checker.forward, checker.reverse], settings: { ...s, productMax: Math.max(s.productMax, 2500) } });
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }
  const names = $derived(r && r.primers.length === 1 ? ['Primer'] : ['Forward', 'Reverse']);
  const verdict = $derived.by(() => {
    if (!r) return null;
    const n = r.products.length;
    if (r.primers.length === 1) return { ok: r.primers[0].sites === 1, t: r.primers[0].sites === 0 ? 'No site on this genome with 3 mismatches or fewer.' : r.primers[0].sites === 1 ? 'One site on this genome.' : `${num(r.primers[0].sites)} sites on this genome.` };
    return n === 1 ? { ok: true, t: `One product expected: ${num(r.products[0].size)} bp${r.products[0].gene ? ` in ${r.products[0].gene}` : ''}.` } : n === 0 ? { ok: false, t: 'No product expected on this genome: the primers do not face each other within 5 kb.' } : { ok: false, t: `${num(n)} products are possible on this genome.` };
  });
  const notes = $derived(r ? [...r.primers.flatMap((p, i) => p.notes.map((x) => `${names[i]}: ${x}`)), ...(r.tmDiff > 3 ? [`The two Tm differ by ${r.tmDiff.toFixed(1)} °C (3 °C or less is better)`] : []), ...(r.dimer?.tm && (r.dimer.tm > 47 || r.dimer.dg < -9) ? [`The two primers form a stable dimer (${dgText(r.dimer)})`] : [])] : []);
</script>

<dialog bind:this={dialog} onclose={() => (checker.open = false)} aria-labelledby="gbx-cp-title">
  <header><h2 id="gbx-cp-title">Check my primers on this genome</h2><HelpButton id="check-primers" /></header>
  <form onsubmit={(e) => { e.preventDefault(); void run(); }}>
    <label>Forward 5′→3′ <input type="text" bind:value={checker.forward} spellcheck="false" autocomplete="off" placeholder="AGAGTTTGATCCTGGCTCAG" /></label>
    <label>Reverse 5′→3′ <input type="text" bind:value={checker.reverse} spellcheck="false" autocomplete="off" placeholder="optional: leave empty to check one primer" /></label>
    <div class="run"><button class="primary" type="submit" disabled={busy || !(checker.forward + checker.reverse).trim()}>{busy ? 'Searching the genome…' : 'Check'}</button><PrimerCriteria /></div>
  </form>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="res">
    {#if r && verdict}
      <p class="verdict" class:good={verdict.ok}>{verdict.t}</p>
      <p class="line">Anneal at <b>{r.annealing} °C</b> to start (3 °C below the lower Tm).</p>
      {#each notes as n (n)}<p class="note">{n}</p>{/each}
      <PrimerDetails oligos={r.primers.map((p, i) => ({ name: names[i], p }))} dimer={r.dimer} products={r.products} />
      {#if r.primers.length === 1}
        <h3>Sites</h3>
        <ul>{#each r.sites[0].slice(0, 30) as s, i (i)}<li>{place({ record: s.record, start: s.start, end: s.start + r.primers[0].seq.length })} ({s.strand > 0 ? '+' : '−'}) · {s.mismatches} mismatches</li>{/each}</ul>
      {/if}
    {/if}
  </div>
  <footer><button onclick={() => r && exportCheckReport(r)} disabled={!r}>PDF report</button><span class="sp"></span><button onclick={() => dialog.close()}>Close</button></footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(760px, calc(100 * var(--vw, 1vw) - 28px)); max-height: calc(100 * var(--vh, 1vh) - 28px); padding: 16px; border: 1px solid var(--line); border-radius: 12px; display: flex; flex-direction: column; gap: 10px; }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, footer, .run { display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  h2 { margin: 0; font-size: 16px; }
  h3 { font-size: 13px; margin: 8px 0 4px; }
  form { display: grid; gap: 8px; }
  form > label { display: grid; grid-template-columns: 110px 1fr; align-items: center; font-size: 13px; }
  form > label input { font-family: var(--mono); height: 32px; padding: 0 8px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--ink); }
  .res { overflow: auto; min-height: 0; }
  .verdict { font-size: 14.5px; font-weight: 700; margin: 4px 0; color: var(--warn-ink); }
  .verdict.good { color: var(--start-codon); }
  .line { margin: 2px 0; font-size: 13px; }
  .note { margin: 2px 0; font-size: 12.5px; color: var(--warn-ink); }
  .err { color: var(--stop); margin: 0; }
  ul { margin: 0; padding-left: 18px; font-size: 12.5px; }
  .sp { flex: 1; }
</style>
