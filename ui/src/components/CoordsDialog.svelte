<script lang="ts">
  // Select a region by typing its coordinates: sequence, primers and
  // translation of the region then appear in the right panel.
  import { onMount } from 'svelte';
  import { app, recordPlace, selectRegion, setView } from '../lib/store.svelte';
  import { tools } from '../lib/tools.svelte';
  import { num } from '../lib/format';

  let dialog: HTMLDialogElement;
  let record = $state(app.record);
  let text = $state(app.region && app.region.record === app.record ? `${app.region.start + 1}-${app.region.end}` : '');
  onMount(() => dialog.showModal());
  const len = $derived(app.genome?.records[record]?.length ?? 0);
  const parsed = $derived.by(() => {
    const m = text.replace(/[,.\s’']/g, '').match(/^(\d+)(?:-|–|:|\.\.|to)(\d+)$/i) ?? text.replace(/[,.’']/g, '').trim().match(/^(\d+)\s+(\d+)$/);
    if (!m) return null;
    const a = Number(m[1]), b = Number(m[2]);
    return { start: Math.min(a, b), end: Math.max(a, b) };
  });
  const problem = $derived(!text.trim() ? '' : !parsed ? 'Write the first and the last base, for example 12000-12850.' : parsed.start < 1 || parsed.end > len ? `This sequence goes from 1 to ${num(len)}.` : '');
  const size = $derived(parsed ? parsed.end - parsed.start + 1 : 0);

  function go(e: Event) {
    e.preventDefault();
    if (!parsed || problem) return;
    app.record = record;
    const pad = Math.max(200, Math.round(size * 0.5));
    setView(Math.max(0, parsed.start - 1 - pad), Math.min(len, parsed.end + pad));
    selectRegion(parsed.start - 1, parsed.end);
    recordPlace();
    dialog.close();
  }
</script>

<dialog bind:this={dialog} onclose={() => (tools.coordsOpen = false)} aria-labelledby="gbx-co-title">
  <form onsubmit={go}>
    <h2 id="gbx-co-title">Select a region by coordinates</h2>
    <p class="hint">The region is selected in the view. In the right panel you can copy its sequence, translate it, add a feature, and design primers (regions of 80 to 20,000 bp).</p>
    {#if (app.genome?.records.length ?? 0) > 1}
      <label>Sequence
        <select bind:value={record}>{#each app.genome!.records as r, i (i)}<option value={i}>{r.name} ({num(r.length)} bp)</option>{/each}</select>
      </label>
    {/if}
    <!-- svelte-ignore a11y_autofocus -->
    <label>From base, to base <input bind:value={text} placeholder="12000-12850" autofocus /></label>
    <p class="hint" class:err={!!problem}>{problem || (parsed ? `${num(size)} bp${size < 80 || size > 20000 ? ': primers are offered only for 80 to 20,000 bp' : ''}` : ' ')}</p>
    <footer>
      <span class="sp"></span>
      <button type="button" onclick={() => dialog.close()}>Cancel</button>
      <button class="primary" type="submit" disabled={!parsed || !!problem}>Select</button>
    </footer>
  </form>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(440px, calc(100 * var(--vw, 1vw) - 28px)); padding: 14px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  h2 { font-size: 15px; margin: 0; }
  .hint { margin: 6px 0 8px; color: var(--ink-muted); font-size: 12.5px; line-height: 1.4; min-height: 1.4em; }
  .err { color: var(--danger, #c0392b); }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12.5px; margin-bottom: 8px; }
  footer { display: flex; gap: 8px; }
  .sp { flex: 1; }
</style>
