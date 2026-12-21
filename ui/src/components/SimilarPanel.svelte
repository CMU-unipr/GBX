<script lang="ts">
  // Similar sequences: BLAST-like search of genes or pasted sequences in the open genomes.
  import { app } from '../lib/store.svelte';
  import { num } from '../lib/format';
  import { tabs, tabLabel } from '../lib/genomes.svelte';
  import { picks, setPicks } from '../lib/selection.svelte';
  import { sim, runSearch, shownHits, goToHit, fmtE, saveHitsXlsx, saveHitsFasta, type SimHit, type SimQuery } from '../lib/homology.svelte';
  import HelpButton from './HelpButton.svelte';

  let pasteOpen = $state(false);
  let open = $state<string | null>(null);
  const key = (q: SimQuery, h: SimHit) => `${q.label}|${h.genomeId}|${h.record}|${h.start}|${h.strand}`;
  const multiGenome = $derived(tabs.list.length > 1);
  const allTargets = $derived(sim.targets.length === 0);
  const sourceName = $derived(tabs.list.find((t) => t.id === sim.sourceGenome));

  function toggleTarget(id: number) {
    const cur = sim.targets.length ? sim.targets : tabs.list.map((t) => t.id);
    const next = cur.includes(id) ? cur.filter((x) => x !== id) : [...cur, id];
    sim.targets = next.length === tabs.list.length ? [] : next;
  }
  const searched = (id: number) => sim.targets.length === 0 || sim.targets.includes(id);

  const totals = $derived.by(() => {
    if (!sim.result) return { hits: 0, withHits: 0 };
    let hits = 0, withHits = 0;
    for (const q of sim.result) {
      const n = shownHits(q).length;
      hits += n;
      if (n) withHits++;
    }
    return { hits, withHits };
  });

  /** tick the genes hit in the current genome (to see them framed, save them…) */
  function tickHits() {
    if (!sim.result || !app.genome) return;
    const ids = new Set<number>();
    for (const q of sim.result) for (const h of shownHits(q)) if (h.genomeId === app.genome.id && h.featureId !== null) ids.add(h.featureId);
    setPicks([...picks.ids, ...ids]);
  }
  const hitsHere = $derived(sim.result ? sim.result.flatMap((q) => shownHits(q)).filter((h) => h.genomeId === app.genome?.id && h.featureId !== null).length : 0);

  function gname(h: SimHit) {
    const t = tabs.list.find((x) => x.id === h.genomeId);
    return t ? tabLabel(t) : h.genome;
  }
  function chunk(s: string, n = 60) {
    const out: string[] = [];
    for (let i = 0; i < s.length; i += n) out.push(s.slice(i, i + n));
    return out;
  }
</script>

<section class="sim" aria-label="Similar sequences">
  <div class="form">
    <div class="line">
      <b>Search</b>
      {#if sim.ids.length}
        <span class="chip" title="Genes chosen in {sourceName ? tabLabel(sourceName) : 'the genome'}">{num(sim.ids.length)} {sim.ids.length === 1 ? 'gene' : 'genes'}{sim.sourceLabel ? `: ${sim.sourceLabel}` : ''}{multiGenome && sourceName ? ` (${tabLabel(sourceName)})` : ''} <button class="x" onclick={() => (sim.ids = [])} aria-label="Remove these genes from the search">×</button></span>
      {:else}
        <span class="dim">no genes chosen</span>
      {/if}
      <button class="sm" onclick={() => (pasteOpen = !pasteOpen)} aria-expanded={pasteOpen}>{pasteOpen ? 'Hide pasted sequences' : sim.fasta.trim() ? 'Pasted sequences ✓' : 'Paste sequences…'}</button>
      <span class="sep"></span>
      <label class="radio"><input type="radio" bind:group={sim.molecule} value="protein" /> Protein <span class="dim">(like blastp)</span></label>
      <label class="radio"><input type="radio" bind:group={sim.molecule} value="dna" /> DNA <span class="dim">(like blastn)</span></label>
    </div>
    {#if pasteOpen}
      <textarea bind:value={sim.fasta} rows="4" spellcheck="false" placeholder={'>my_query\nMKTAYIAKQRQISFVKSHFSRQ…   (FASTA, one or more sequences; protein or DNA is recognised by itself)'} aria-label="Sequences to search"></textarea>
    {/if}
    <div class="line">
      <b>in</b>
      {#each tabs.list as t (t.id)}
        <label class="gchk" title={t.name}><input type="checkbox" checked={searched(t.id)} onchange={() => toggleTarget(t.id)} /> {tabLabel(t)}</label>
      {/each}
      {#if !multiGenome}<span class="dim">(open more genomes with “+ Genome” to search across them)</span>{/if}
      <span class="sep"></span>
      <label title="Expected number of hits this good by chance: smaller = stricter">E-value ≤
        <select bind:value={sim.evalue}>
          <option value={1e-3}>0.001</option>
          <option value={1e-5}>1e-5</option>
          <option value={1e-10}>1e-10</option>
          <option value={1e-20}>1e-20</option>
          <option value={1e-50}>1e-50</option>
        </select>
      </label>
      <button class="primary" onclick={runSearch} disabled={sim.busy || (!sim.ids.length && !sim.fasta.trim()) || (!allTargets && !sim.targets.length)}>{sim.busy ? 'Searching…' : 'Search'}</button>
      <HelpButton id="similarity" />
    </div>
  </div>

  {#if sim.error}<p class="err">{sim.error}</p>{/if}

  {#if sim.result}
    <div class="filters">
      <span><b>{num(totals.hits)}</b> hits for {num(totals.withHits)} of {num(sim.result.length)} {sim.result.length === 1 ? 'query' : 'queries'} <span class="dim">({sim.seconds.toFixed(1)} s)</span></span>
      <label>identity ≥ <input type="number" min="0" max="100" step="5" bind:value={sim.minIdentity} /> %</label>
      <label title="Share of the query covered by the alignment">query covered ≥ <input type="number" min="0" max="100" step="10" bind:value={sim.minCoverage} /> %</label>
      <label><input type="checkbox" bind:checked={sim.hideSelf} /> hide the query gene itself</label>
      <span class="sep"></span>
      <button class="sm" onclick={tickHits} disabled={!hitsHere} title="Tick the genes hit in the genome shown, to see them framed in the view or save them together">Select hits here ({hitsHere})</button>
      <button class="sm" onclick={saveHitsFasta} disabled={!totals.hits}>Save hits FASTA…</button>
      <button class="sm" onclick={saveHitsXlsx} disabled={!totals.hits}>Save table (Excel)…</button>
    </div>
    <div class="res">
      <table>
        <thead>
          <tr>
            <th></th>
            {#if multiGenome}<th>Genome</th>{/if}
            <th>Hit</th>
            <th>Product</th>
            <th class="r" title="Identical positions in the alignment">Identity</th>
            <th class="r" title="Share of the query covered by the alignment">Query cov.</th>
            <th class="r">Aligned</th>
            <th class="r" title="Expected number of hits this good by chance in the searched genomes">E-value</th>
            <th class="r">Bits</th>
          </tr>
        </thead>
        <tbody>
          {#each sim.result as q (q.label + q.length)}
            {@const hs = shownHits(q)}
            <tr class="qrow">
              <td colspan={multiGenome ? 9 : 8}><b>{q.label}</b> <span class="dim">{q.description} · {num(q.length)} {q.molecule === 'protein' ? 'aa' : 'nt'} · {hs.length ? `${hs.length} ${hs.length === 1 ? 'hit' : 'hits'}` : 'no hit'}</span></td>
            </tr>
            {#each hs as h (key(q, h))}
              {@const k = key(q, h)}
              <tr class="hit" class:here={h.genomeId === app.genome?.id} onclick={() => goToHit(h)} title="Show this hit in the genome view">
                <td><button class="tw" onclick={(e) => { e.stopPropagation(); open = open === k ? null : k; }} aria-expanded={open === k} aria-label="Show the alignment">{open === k ? '▾' : '▸'}</button></td>
                {#if multiGenome}<td class="ell dim">{gname(h)}</td>{/if}
                <td class="mono ell">{h.locusTag || (h.featureId === null ? `${h.recordName}:${num(h.start + 1)}–${num(h.end)}` : h.gene)}{h.gene && h.locusTag ? ` ${h.gene}` : ''}{q.molecule === 'dna' ? (h.strand < 0 ? ' (−)' : ' (+)') : ''}</td>
                <td class="ell" title={h.product}>{h.product || (h.featureId === null ? 'outside annotated genes' : '')}</td>
                <td class="r num">{h.identity.toFixed(1)} %</td>
                <td class="r num">{h.qCov.toFixed(0)} %</td>
                <td class="r num">{num(h.alnLen)}</td>
                <td class="r num">{fmtE(h.evalue)}</td>
                <td class="r num">{h.bits.toFixed(0)}</td>
              </tr>
              {#if open === k}
                <tr class="alnrow">
                  <td colspan={multiGenome ? 9 : 8}>
                    <p class="dim">Query {h.qStart}–{h.qEnd} vs hit {h.sStart}–{h.sEnd}{q.molecule === 'protein' ? ` of ${num(h.subjectLen)} aa` : ''} · identities {h.identity.toFixed(1)} %{q.molecule === 'protein' ? ` · positives ${h.positives.toFixed(1)} %` : ''} · gaps {h.gaps}</p>
                    <pre class="aln">{#each chunk(h.alignment.query) as row, i (i)}Query {row}
      {chunk(h.alignment.mid)[i]}
Hit   {chunk(h.alignment.subject)[i]}

{/each}</pre>
                  </td>
                </tr>
              {/if}
            {/each}
          {/each}
        </tbody>
      </table>
    </div>
  {:else if !sim.busy}
    <p class="empty">
      Find genes similar to the ones you choose, in this genome (paralogs) or in other open genomes (orthologs), like BLAST but computed by GBX on this computer, with no internet.
      Tick genes in the <b>Genes</b> list (or select them from a list of locus tags), then right-click → <b>Find similar sequences</b>; or paste a sequence above.
      Results: identity, how much of the query is covered, E-value (the smaller, the less likely by chance); click a hit to see it in the genome, ▸ for the alignment.
    </p>
  {:else}
    <p class="empty">Searching… (the first search in a genome also prepares its proteins: a few seconds)</p>
  {/if}
</section>

<style>
  .sim {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    background: var(--surface);
    border-top: 1px solid var(--line);
    font-size: 12.5px;
  }
  .form {
    padding: 6px 10px;
    border-bottom: 1px solid var(--line);
    display: grid;
    gap: 6px;
  }
  .line,
  .filters {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 6px 10px;
  }
  .filters {
    padding: 5px 10px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  .filters input[type='number'] {
    width: 54px;
  }
  .sep {
    flex: 1;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 2px 4px 2px 8px;
    border-radius: 12px;
    background: color-mix(in oklab, var(--accent) 14%, transparent);
    max-width: 420px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chip .x {
    border: none;
    background: none;
    height: 20px;
    padding: 0 4px;
  }
  .radio,
  .gchk {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    white-space: nowrap;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 12px;
  }
  .dim {
    color: var(--ink-muted);
  }
  .err {
    color: var(--danger, #b3261e);
    margin: 6px 10px;
  }
  .empty {
    margin: 12px;
    max-width: 900px;
    color: var(--ink-muted);
    line-height: 1.5;
  }
  .res {
    overflow: auto;
    flex: 1;
    min-height: 0;
  }
  table {
    border-collapse: collapse;
    width: 100%;
  }
  th {
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--surface);
    text-align: left;
    font-weight: 600;
    padding: 5px 8px;
    border-bottom: 1px solid var(--line);
  }
  td {
    padding: 3px 8px;
    border-bottom: 1px solid color-mix(in oklab, var(--line) 60%, transparent);
    max-width: 420px;
  }
  .qrow td {
    background: var(--panel);
    padding-top: 6px;
  }
  .hit {
    cursor: pointer;
  }
  .hit:hover {
    background: var(--hover-bg, var(--panel));
  }
  .hit.here td:nth-child(2) {
    font-weight: 600;
  }
  .r {
    text-align: right;
  }
  .num {
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mono,
  .aln {
    font-family: var(--mono, ui-monospace, monospace);
  }
  .tw {
    border: none;
    background: none;
    height: 20px;
    width: 20px;
    padding: 0;
  }
  .aln {
    margin: 4px 0 8px;
    font-size: 12px;
    line-height: 1.35;
    white-space: pre;
    overflow-x: auto;
  }
  .alnrow p {
    margin: 4px 0 0;
  }
</style>
