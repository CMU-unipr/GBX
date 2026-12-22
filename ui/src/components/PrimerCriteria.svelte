<script lang="ts">
  import { crit, MODES, setMode } from '../lib/primers.svelte';
  let { onchange }: { onchange?: () => void } = $props();
  let more = $state(false);
</script>

<div class="crit">
  <label class="wide">Purpose
    <select value={crit.mode} onchange={(e) => { setMode(e.currentTarget.value as typeof crit.mode); onchange?.(); }} title={MODES.find((m) => m.id === crit.mode)?.hint}>
      {#each MODES as m (m.id)}<option value={m.id}>{m.label}</option>{/each}
    </select>
  </label>
  {#if crit.mode === 'whole'}
    <label title="How far outside the gene the primers may be">Primers within <input type="number" min="30" max="2000" bind:value={crit.flank} /> bp of the gene</label>
  {:else}
    <label>Product <input type="number" min="50" max="5000" bind:value={crit.productMin} /> – <input type="number" min="60" max="5000" bind:value={crit.productMax} /> bp</label>
  {/if}
  <label>Tm <input type="number" min="45" max="75" step="0.5" bind:value={crit.optTm} /> ± <input type="number" min="0.5" max="8" step="0.5" bind:value={crit.tmRange} /> °C</label>
  <button class="link" onclick={() => (more = !more)} aria-expanded={more}>{more ? 'Fewer settings' : 'More settings'}</button>
  {#if more}
    <label>Length <input type="number" min="15" max="36" bind:value={crit.minLen} /> – <input type="number" min="15" max="36" bind:value={crit.maxLen} /> nt</label>
    <label>GC <input type="number" min="0" max="100" bind:value={crit.minGc} /> – <input type="number" min="0" max="100" bind:value={crit.maxGc} /> %</label>
    <label title="One to three G or C among the last five bases"><input type="checkbox" bind:checked={crit.clamp} /> G/C at the 3′ end</label>
    <span class="mix">Reaction:
      <label>Na⁺/K⁺ <input type="number" min="1" max="1000" bind:value={crit.naMm} /> mM</label>
      <label>Mg²⁺ <input type="number" min="0" max="20" step="0.1" bind:value={crit.mgMm} /> mM</label>
      <label>dNTP <input type="number" min="0" max="10" step="0.1" bind:value={crit.dntpMm} /> mM</label>
      <label>primer <input type="number" min="1" max="5000" bind:value={crit.oligoNm} /> nM</label>
    </span>
  {/if}
</div>

<style>
  .crit { display: flex; flex-wrap: wrap; gap: 6px 14px; align-items: center; font-size: 12.5px; }
  label { display: inline-flex; gap: 5px; align-items: center; }
  input[type='number'] { width: 58px; height: 26px; padding: 0 5px; border: 1px solid var(--line); border-radius: 5px; background: var(--surface); }
  .mix { display: flex; flex-wrap: wrap; gap: 6px 12px; align-items: center; }
  .link { height: auto; border: none; background: none; padding: 0; color: var(--accent); font-size: 12px; }
  .link:hover { text-decoration: underline; background: none; }
</style>
