<script lang="ts">
  // Everything about a set of oligos: numbers, structures, sites and products on the genome.
  import { dgText, place, type Primer, type Product, type Structure } from '../lib/primers.svelte';
  import { setView, showRecord, recordPlace } from '../lib/store.svelte';
  import { num } from '../lib/format';
  let { oligos, dimer, products }: { oligos: { name: string; p: Primer }[]; dimer: Structure | null; products: Product[] } = $props();
  const drawings = $derived([
    ...oligos.flatMap((o) => [{ t: `${o.name}: hairpin`, s: o.p.hairpin }, { t: `${o.name}: self-dimer`, s: o.p.selfDimer }]),
    ...(dimer ? [{ t: 'Forward with reverse', s: dimer }] : []),
  ].filter((d) => d.s.tm !== null));
  function go(p: Product) {
    showRecord(p.record, p.start - 200, p.end + 200);
    setView(p.start - 200, p.end + 200);
    recordPlace();
  }
</script>

<dl class="o">
  {#each oligos as o (o.name)}
    <dt>{o.name} <span>{o.p.seq.length} nt · Tm {o.p.tm.toFixed(1)} °C · GC {Math.round(o.p.gc)}%</span></dt>
    <dd>Hairpin: {dgText(o.p.hairpin)}</dd>
    <dd title="Two copies of the same primer">Self-dimer: {dgText(o.p.selfDimer)}</dd>
    <dd title="Places of the genome with 3 mismatches or fewer">Sites on the genome: {o.p.sites}</dd>
  {/each}
</dl>
{#if dimer}<p class="line">Dimer between the two primers: {dgText(dimer)}</p>{/if}
<details>
  <summary>Structures ({drawings.length})</summary>
  {#each drawings as d (d.t)}
    <p class="line">{d.t}: {dgText(d.s)}{d.s.end3 ? ' · includes a 3′ end' : ''}</p>
    <pre>{d.s.drawing.join('\n')}</pre>
  {/each}
</details>
<details open={products.length > 1}>
  <summary>Products on the genome ({products.length})</summary>
  {#if !products.length}<p class="line">No product expected.</p>{/if}
  <ul>
    {#each products.slice(0, 20) as p, i (i)}
      <li><button class="link" onclick={() => go(p)} title="Show it in the genome view">{place(p)}</button> · {num(p.size)} bp{p.gene ? ` · ${p.gene}` : ''} · mismatches {p.mismatches[0]} + {p.mismatches[1]}{p.intended ? ' · expected' : ''}{p.ends[0] === p.ends[1] ? ` · from ${p.ends[0]} alone` : ''}</li>
    {/each}
  </ul>
  {#if products.length > 20}<p class="line">and {products.length - 20} more</p>{/if}
</details>

<style>
  .o { margin: 8px 0 4px; font-size: 12px; line-height: 1.45; }
  dt { font-weight: 700; margin-top: 5px; }
  dt span { font-weight: 400; color: var(--ink-muted); }
  dd { margin: 0 0 0 10px; }
  .line { font-size: 12px; margin: 5px 0 2px; }
  pre { font-family: var(--mono); font-size: 11px; line-height: 1.25; margin: 0 0 6px; overflow-x: auto; user-select: text; }
  summary { cursor: pointer; font-size: 12px; margin-top: 4px; }
  ul { margin: 4px 0; padding-left: 16px; font-size: 12px; line-height: 1.5; }
  .link { height: auto; border: none; background: none; padding: 0; color: var(--accent); font-size: inherit; }
</style>
