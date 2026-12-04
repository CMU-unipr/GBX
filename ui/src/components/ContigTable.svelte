<script lang="ts">
  // Summary of every record/contig: size, GC, genes and mean RNA-seq depth.
  import { call } from '../lib/api';
  import { app, recordPlace, showRecord } from '../lib/store.svelte';
  import { bp, num, dec } from '../lib/format';
  import { rna, conditionColor } from '../lib/samples.svelte';
  import HelpButton from './HelpButton.svelte';

  interface Row {
    index: number;
    name: string;
    definition: string;
    length: number;
    circular: boolean;
    gc: number | null;
    genes: number;
    cds: number;
    rnas: number;
    pseudo: number;
    depth: (number | null)[];
  }

  let rows = $state<Row[]>([]);
  let key = '';
  const samples = $derived(rna.samples.filter((s) => s.status === 'done'));

  $effect(() => {
    const g = app.genome;
    if (!g) return;
    const k = `${g.id}:${samples.map((s) => s.id).join(',')}:${rna.version}`;
    if (k === key) return;
    key = k;
    call<Row[]>('contig_stats', { genomeId: g.id, sampleIds: samples.map((s) => s.id) }).then((r) => (rows = r));
  });

  let sortKey = $state<string>('');
  let sortDir = $state(-1);
  const sorted = $derived.by(() => {
    if (!sortKey) return rows;
    const k = sortKey;
    const v = (r: Row): number | string =>
      k === 'name' ? r.name : k.startsWith('d') ? (r.depth[Number(k.slice(1))] ?? -1) : ((r as unknown as Record<string, number>)[k] ?? -1);
    return [...rows].sort((a, b) => {
      const x = v(a), y = v(b);
      return (typeof x === 'string' ? x.localeCompare(String(y), 'en', { numeric: true }) : x - (y as number)) * sortDir;
    });
  });
  function sortBy(k: string) {
    if (sortKey === k) sortDir = -sortDir;
    else {
      sortKey = k;
      sortDir = k === 'name' ? 1 : -1;
    }
  }
  const arrow = (k: string) => (sortKey === k ? (sortDir === 1 ? ' ↑' : ' ↓') : '');

  const meanGc = $derived.by(() => {
    const w = rows.filter((r) => r.gc !== null);
    const L = w.reduce((a, r) => a + r.length, 0);
    return L ? w.reduce((a, r) => a + (r.gc ?? 0) * r.length, 0) / L : null;
  });
  const total = $derived(rows.reduce((a, r) => a + r.length, 0));

  function gcFlag(gc: number | null) {
    return gc !== null && meanGc !== null && Math.abs(gc - meanGc) > 0.05;
  }
  function shortDef(def: string) {
    const m = def.match(/\b(chromosome[^,]*|plasmid[^,]*|contig[^,]*|scaffold[^,]*)/i);
    return m ? m[1] : def;
  }
  const fd = (v: number | null) => (v === null ? '—' : v >= 100 ? num(Math.round(v)) : dec(v, 1));
</script>

<section class="ct" aria-label="Contigs">
  <div class="toolbar">
    <strong>{num(rows.length)} {rows.length === 1 ? 'sequence' : 'sequences'}</strong>
    <span class="dim">{bp(total)} in total{meanGc !== null ? ` · GC ${dec(meanGc * 100, 1)}%` : ''}</span>
    <span class="sp"></span>
    <span class="dim">Click a row to show the contig · PageUp / PageDown move between contigs</span>
    <HelpButton id="contigs" label="How to read this table" />
  </div>
  <div class="scroll">
    <table>
      <thead>
        <tr>
          <th class="l"><button onclick={() => sortBy('name')}>Contig{arrow('name')}</button></th>
          <th class="l">Description</th>
          <th><button onclick={() => sortBy('length')}>Length{arrow('length')}</button></th>
          <th><button onclick={() => sortBy('gc')} title="GC content; values more than 5 points from the genome average are marked">GC %{arrow('gc')}</button></th>
          <th><button onclick={() => sortBy('genes')}>Genes{arrow('genes')}</button></th>
          <th><button onclick={() => sortBy('cds')}>CDS{arrow('cds')}</button></th>
          <th><button onclick={() => sortBy('rnas')}>RNA{arrow('rnas')}</button></th>
          <th><button onclick={() => sortBy('pseudo')}>Pseudo{arrow('pseudo')}</button></th>
          {#each samples as s, j (s.id)}
            <th title="Mean read depth of {s.name} on each contig (reads per base)">
              <button onclick={() => sortBy('d' + j)}><i style:background={conditionColor(s.condition)}></i>{s.name}{arrow('d' + j)}</button>
            </th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each sorted as r (r.index)}
          <tr class:sel={r.index === app.record} onclick={() => { showRecord(r.index); recordPlace(); }}>
            <td class="l strong">{r.name}{r.circular ? ' ○' : ''}</td>
            <td class="l ell" title={r.definition}>{shortDef(r.definition)}</td>
            <td>{num(r.length)}</td>
            <td class:flag={gcFlag(r.gc)} title={gcFlag(r.gc) ? 'GC content clearly different from the genome average: possible plasmid, phage or foreign DNA' : ''}>{r.gc === null ? '—' : dec(r.gc * 100, 1)}</td>
            <td>{num(r.genes)}</td>
            <td>{num(r.cds)}</td>
            <td>{num(r.rnas)}</td>
            <td>{r.pseudo ? num(r.pseudo) : ''}</td>
            {#each r.depth as d, j (j)}<td>{fd(d)}</td>{/each}
          </tr>
        {/each}
      </tbody>
    </table>
    {#if samples.length}
      <p class="hint">Depth = average number of reads covering each base of the contig. Comparing contigs shows, for example, whether plasmid genes are transcribed more or less than the chromosome on average.</p>
    {/if}
  </div>
</section>

<style>
  .ct {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
  }
  .toolbar {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
    font-size: 12.5px;
    flex-wrap: wrap;
  }
  .sp {
    flex: 1;
  }
  .dim {
    color: var(--ink-muted);
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-bottom: 10px;
  }
  table {
    border-collapse: collapse;
    font-size: 12.5px;
    min-width: 100%;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--panel);
    border-bottom: 1px solid var(--line);
    text-align: right;
    padding: 0 10px;
    white-space: nowrap;
  }
  th button {
    height: 26px;
    border: none;
    background: none;
    padding: 0;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-muted);
  }
  th.l,
  td.l {
    text-align: left;
  }
  th i {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    margin-right: 5px;
  }
  th:not(:has(button)) {
    font-size: 12px;
    color: var(--ink-muted);
  }
  td {
    padding: 4px 10px;
    text-align: right;
    border-bottom: 1px solid var(--line);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: var(--hover-bg, var(--panel));
  }
  tr.sel {
    background: var(--selected-bg);
  }
  .strong {
    font-weight: 700;
  }
  .ell {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .flag {
    color: var(--warn, #b26b00);
    font-weight: 700;
  }
  .hint {
    font-size: 11.5px;
    color: var(--ink-muted);
    padding: 6px 12px;
    margin: 0;
    max-width: 100ch;
  }
</style>
