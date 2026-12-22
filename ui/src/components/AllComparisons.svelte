<script lang="ts">
  // Every pair of conditions at once: a table of counts and the genes shared between comparisons.
  import { rna, comparisonPairs, currentAll, runAllComparisons, type DeData } from '../lib/samples.svelte';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { saveXlsx } from '../lib/api';
  import { slug } from '../lib/figure';
  import { num, dec } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  let { onpick }: { onpick: () => void } = $props();
  const pairs = $derived(comparisonPairs());
  const all = $derived(currentAll());

  $effect(() => {
    if (!all && !rna.allBusy && pairs.length) void runAllComparisons();
  });

  const isUp = (d: DeData, i: number) => { const g = d.genes[i]; return g.padj !== null && g.padj < rna.fdr && g.log2fc > 0; };
  const isDown = (d: DeData, i: number) => { const g = d.genes[i]; return g.padj !== null && g.padj < rna.fdr && g.log2fc < 0; };
  const counts = $derived((all?.items ?? []).map((d) => ({ d, up: d.genes.filter((_, i) => isUp(d, i)).length, down: d.genes.filter((_, i) => isDown(d, i)).length })));

  // genes significant in the ticked comparisons
  let picked = $state<number[]>([]);
  $effect(() => { void all?.key; picked = all ? all.items.map((_, i) => i).slice(0, 3) : []; });
  let same = $state(false);
  const shared = $derived.by(() => {
    const c = rna.counts;
    if (!all || !c || !picked.length) return [];
    const sel = picked.map((k) => all.items[k]);
    return sel[0].featureIds.flatMap((id, i) => {
      const up = sel.every((d) => isUp(d, i)), down = sel.every((d) => isDown(d, i));
      const any = sel.every((d) => isUp(d, i) || isDown(d, i));
      if (!(same ? up || down : any)) return [];
      const f = c.features[c.row.get(id) ?? -1];
      return f ? [{ f, lfc: sel.map((d) => d.genes[i].log2fc) }] : [];
    });
  });
  const title = (d: DeData) => `${d.b} vs ${d.a}`;
  const cell = (a: string, b: string) => counts.find((x) => x.d.a === a && x.d.b === b);

  function open(d: DeData) {
    rna.deTest = 'pair';
    rna.deA = d.a;
    rna.deB = d.b;
    onpick();
  }
  function go(f: { id: number; record: number; start: number; end: number; strand: number }) {
    focusFeature(f);
    recordPlace();
  }
  async function save() {
    const c = rna.counts;
    if (!all || !c) return;
    const heads = ['Gene', 'Name', 'Product'];
    const gene = (id: number) => { const f = c.features[c.row.get(id) ?? -1]; return [f?.label ?? '', f?.name ?? '', f?.product ?? '']; };
    const summary = counts.map(({ d, up, down }) => [d.b, d.a, d.nB, d.nA, up, down, d.genes.filter((g) => g.padj !== null).length, d.method]);
    const wide = all.items[0].featureIds.map((id, i) => [...gene(id), ...all.items.flatMap((d) => [d.genes[i].log2fc, d.genes[i].padj])]);
    const sheets = all.items.map((d): [string, string[], (string | number | null)[][]] => [title(d), [...heads, 'baseMean', `Mean ${d.a}`, `Mean ${d.b}`, 'log2FC', 'log2FC shrunken', 'SE', 'p-value', 'padj'], d.featureIds.map((id, i) => { const g = d.genes[i]; return [...gene(id), g.baseMean, g.meanA, g.meanB, g.log2fc, g.shrunkLfc ?? null, g.lfcSe, g.pvalue, g.padj]; })]);
    if (await saveXlsx(`${slug(app.genome?.name ?? 'genome')}_all_comparisons.xlsx`, 'Summary', ['Compared', 'Reference', 'n compared', 'n reference', `Up (padj < ${rna.fdr})`, `Down (padj < ${rna.fdr})`, 'Genes tested', 'Method'], summary, [['All genes', [...heads, ...all.items.flatMap((d) => [`log2FC ${title(d)}`, `padj ${title(d)}`])], wide], ...sheets])) notify('Saved all the comparisons (Excel, one sheet each)');
  }
</script>

<div class="all">
  {#if !all}
    <p class="wait" role="status">Comparing every pair of conditions: {Math.max(1, rna.allBusy)} of {pairs.length}…</p>
  {:else}
    <div class="left">
      <h4>Genes that change (padj &lt; {rna.fdr}) <HelpButton id="all-comparisons" /></h4>
      <table class="mx">
        <thead><tr><th></th>{#each all.conditions.slice(0, -1) as a (a)}<th scope="col">against {a}</th>{/each}</tr></thead>
        <tbody>
          {#each all.conditions.slice(1) as b (b)}
            <tr>
              <th scope="row">{b}</th>
              {#each all.conditions.slice(0, -1) as a (a)}
                {@const x = cell(a, b)}
                <td>{#if x}<button onclick={() => open(x.d)} title="Open {b} against {a}">{#if x.d.tested}<b class="up">↑ {num(x.up)}</b> <b class="down">↓ {num(x.down)}</b>{:else}no test{/if}</button>{/if}</td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
      <p class="hint">↑ higher, ↓ lower in the condition of the row. Click to open a comparison.</p>
      <button onclick={save}>Save all as Excel…</button>
    </div>
    <div class="right">
      <h4>Genes shared between comparisons: {num(shared.length)}</h4>
      <div class="picks">
        {#each all.items as d, i (title(d))}<label><input type="checkbox" value={i} bind:group={picked} /> {title(d)}</label>{/each}
        <label class="sameway"><input type="checkbox" bind:checked={same} /> same direction only</label>
      </div>
      <div class="list">
        <table>
          <thead><tr><th>Gene</th>{#each picked as k (k)}<th class="r">{title(all.items[k])}</th>{/each}<th>Product</th></tr></thead>
          <tbody>
            {#each shared.slice(0, 400) as s (s.f.id)}
              <tr><td><button class="link" onclick={() => go(s.f)}>{s.f.label}{s.f.name !== s.f.label ? ` ${s.f.name}` : ''}</button></td>{#each s.lfc as v, i (i)}<td class="r" class:up={v > 0} class:down={v < 0}>{dec(v)}</td>{/each}<td class="dim">{s.f.product}</td></tr>
            {/each}
          </tbody>
        </table>
        {#if shared.length > 400}<p class="hint">First 400 shown; the Excel file has all the genes.</p>{/if}
        {#if !shared.length}<p class="hint">{picked.length ? 'No gene is significant in all the ticked comparisons.' : 'Tick at least one comparison.'}</p>{/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .all { flex: 1; min-height: 0; display: flex; gap: 18px; padding: 10px 14px; overflow: auto; font-size: 12.5px; }
  .left { flex: none; }
  .right { flex: 1; min-width: 300px; display: flex; flex-direction: column; min-height: 0; }
  h4 { margin: 0 0 6px; font-size: 13px; }
  table { border-collapse: collapse; }
  .mx td, .mx th { padding: 3px 5px; border: 1px solid var(--line); text-align: left; }
  .mx td button { white-space: nowrap; }
  .list { overflow: auto; min-height: 120px; flex: 1; border: 1px solid var(--line); border-radius: 6px; }
  .list table { width: 100%; }
  .list th { position: sticky; top: 0; background: var(--surface); text-align: left; padding: 4px 8px; border-bottom: 1px solid var(--line); }
  .list td { padding: 2px 8px; }
  .r { text-align: right !important; font-variant-numeric: tabular-nums; white-space: nowrap; }
  .picks { display: flex; flex-wrap: wrap; gap: 4px 12px; margin-bottom: 6px; }
  .sameway { font-weight: 600; }
  .up { color: #c0392b; }
  .down { color: #2563a8; }
  .dim, .hint { color: var(--ink-muted); }
  .hint { font-size: 12px; margin: 6px 0; }
  .wait { margin: auto; }
  .link { height: auto; border: none; background: none; padding: 0; color: var(--accent); }
</style>
