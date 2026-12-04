<script lang="ts">
  // Variants from VCF files with their effect on the annotated genes.
  import { app, focusFeature, notify, recordPlace, selectRegion, setView, showRecord } from '../lib/store.svelte';
  import { call, saveText } from '../lib/api';
  import { num, dec } from '../lib/format';
  import { tracks, chooseTracks, EFFECT_COLORS, type Variant } from '../lib/tracks.svelte';
  import HelpButton from './HelpButton.svelte';

  const vcfs = $derived(tracks.list.filter((t) => t.kind === 'variants'));
  let trackId = $state<number | null>(null);
  let all = $state<Variant[]>([]);
  let total = $state(0);
  let loadedKey = '';
  let effFilter = $state('');
  let text = $state('');
  let minFreq = $state(0);
  let onlyPass = $state(false);

  $effect(() => {
    if (vcfs.length && (trackId === null || !vcfs.some((t) => t.id === trackId))) trackId = vcfs[vcfs.length - 1].id;
    if (!vcfs.length) trackId = null;
  });
  $effect(() => {
    const id = trackId;
    void app.version;
    const key = `${id}:${app.version}`;
    if (id === null || key === loadedKey) return;
    loadedKey = key;
    call<{ items: Variant[]; total: number }>('list_variants', { trackId: id }).then((r) => {
      all = r.items;
      total = r.total;
    });
  });

  const ORDER = ['nonsense', 'frameshift', 'start lost', 'stop lost', 'start changed', 'missense', 'in-frame deletion', 'in-frame insertion', 'synonymous', 'upstream', 'non-coding gene', 'intergenic'];
  const counts = $derived.by(() => {
    const c: Record<string, number> = {};
    for (const v of all) c[v.effect] = (c[v.effect] ?? 0) + 1;
    return c;
  });
  const shown = $derived.by(() => {
    const q = text.trim().toLowerCase();
    return all.filter(
      (v) =>
        (!effFilter || (effFilter === 'protein' ? ['nonsense', 'frameshift', 'start lost', 'stop lost', 'start changed', 'missense', 'in-frame deletion', 'in-frame insertion'].includes(v.effect) : v.effect === effFilter)) &&
        (!onlyPass || v.filter === 'PASS' || v.filter === '.') &&
        (v.freq === null || v.freq >= minFreq / 100) &&
        (!q || (v.gene ?? '').toLowerCase().includes(q) || v.change.toLowerCase().includes(q) || String(v.pos + 1).includes(q)),
    );
  });
  const impactful = $derived(['nonsense', 'frameshift', 'start lost', 'stop lost'].reduce((a, k) => a + (counts[k] ?? 0), 0));
  const rec = (i: number) => app.genome?.records[i]?.name ?? String(i);

  function open(v: Variant) {
    const pad = 150;
    if (app.record !== v.record) showRecord(v.record, Math.max(0, v.pos - pad), v.pos + pad);
    else setView(v.pos - pad, v.pos + pad);
    if (v.geneId !== null && v.effect !== 'upstream' && v.effect !== 'intergenic') focusFeature({ id: v.geneId, record: v.record, start: Math.max(0, v.pos - pad), end: v.pos + pad });
    else selectRegion(v.pos, v.pos + v.reference.length);
    setView(v.pos - pad, v.pos + pad);
    app.lensCenter = v.pos;
    recordPlace();
  }

  async function exportCsv() {
    const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    const lines = ['contig,position,ref,alt,type,effect,gene,change,codon,frequency,depth,qual,filter'];
    for (const v of shown) lines.push([rec(v.record), v.pos + 1, v.reference, v.alt, v.kind, v.effect, v.gene ?? '', v.change, v.codon, v.freq ?? '', v.depth ?? '', v.qual ?? '', v.filter].map((x) => esc(String(x))).join(','));
    const t = vcfs.find((x) => x.id === trackId);
    if (await saveText(`${(t?.name ?? 'variants').replace(/\.vcf$/i, '')}_effects.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${num(shown.length)} variants`);
  }
</script>

<section class="vp" aria-label="Variants">
  {#if !vcfs.length}
    <p class="none">
      Load a VCF file (from a variant caller such as Snippy, breseq, bcftools or GATK, made against this genome) to see each mutation in the view and its effect on the genes: synonymous, missense, nonsense, frameshift or upstream of a gene.
      <button class="primary" onclick={chooseTracks}>Load a VCF file</button>
      <HelpButton id="variants" label="What is a VCF?" />
    </p>
  {:else}
    <div class="toolbar">
      {#if vcfs.length > 1}
        <select bind:value={trackId} aria-label="VCF file">{#each vcfs as t (t.id)}<option value={t.id}>{t.name}</option>{/each}</select>
      {/if}
      <select bind:value={effFilter} aria-label="Effect">
        <option value="">All effects ({num(all.length)})</option>
        <option value="protein">Changes the protein</option>
        {#each ORDER.filter((k) => counts[k]) as k (k)}<option value={k}>{k} ({counts[k]})</option>{/each}
      </select>
      <input type="search" placeholder="Gene, change or position" bind:value={text} aria-label="Filter variants" />
      <label title="Hide variants found in less than this share of the reads">Min frequency <input type="number" min="0" max="100" step="5" bind:value={minFreq} />%</label>
      <label class="check"><input type="checkbox" bind:checked={onlyPass} /> Only PASS</label>
      <span class="sp"></span>
      <button onclick={chooseTracks}>Load another file</button>
      <button onclick={exportCsv} disabled={!shown.length}>Export CSV</button>
      <HelpButton id="variants" label="How to read this" />
    </div>
    <p class="summary">
      <strong>{num(total)}</strong> variants{impactful ? `; ${impactful} probably disrupt a protein (nonsense, frameshift, start or stop lost)` : ''}{counts.missense ? `; ${counts.missense} change one amino acid` : ''}{counts.synonymous ? `; ${counts.synonymous} are silent` : ''}{counts.upstream ? `; ${counts.upstream} lie just upstream of a gene (possible promoter or RBS changes)` : ''}.
      Effects are computed from the annotation with the genome's genetic code; click a row to see the variant and the gene.
    </p>
    <div class="scroll">
      <table>
        <thead>
          <tr><th class="l">Position</th><th class="l">Change</th><th class="l">Effect</th><th class="l">Gene</th><th class="l">Protein</th><th class="l">Codon</th><th title="Share of reads with the variant">Freq.</th><th title="Read depth">Depth</th><th class="l">Filter</th></tr>
        </thead>
        <tbody>
          {#each shown.slice(0, 3000) as v, i (i)}
            <tr onclick={() => open(v)}>
              <td class="l mono">{rec(v.record)}:{num(v.pos + 1)}</td>
              <td class="l mono">{v.reference.length > 8 ? v.reference.slice(0, 7) + '…' : v.reference}&gt;{v.alt.length > 8 ? v.alt.slice(0, 7) + '…' : v.alt}</td>
              <td class="l"><span class="chip" style:color={EFFECT_COLORS[v.effect]} style:border-color={EFFECT_COLORS[v.effect]}>{v.effect}</span></td>
              <td class="l"><b>{v.gene ?? ''}</b></td>
              <td class="l mono">{v.change}</td>
              <td class="l mono">{v.codon}</td>
              <td>{v.freq === null ? '' : `${dec(v.freq * 100, 0)}%`}</td>
              <td>{v.depth ?? ''}</td>
              <td class="l dim">{v.filter}</td>
            </tr>
          {/each}
        </tbody>
      </table>
      {#if shown.length > 3000}<p class="hint">First 3,000 of {num(shown.length)} shown: use the filters or export the table.</p>{/if}
    </div>
  {/if}
</section>

<style>
  .vp {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
    font-size: 12.5px;
  }
  .toolbar label {
    display: flex;
    gap: 5px;
    align-items: center;
  }
  .toolbar input[type='number'] {
    width: 60px;
  }
  .toolbar input[type='search'] {
    width: 170px;
  }
  .sp {
    flex: 1;
  }
  .summary {
    margin: 0;
    padding: 8px 14px;
    font-size: 12.5px;
    line-height: 1.5;
    border-bottom: 1px solid var(--line);
    max-width: 130ch;
  }
  .scroll {
    flex: 1;
    min-height: 0;
    overflow: auto;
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
    padding: 5px 10px;
    font-size: 12px;
    color: var(--ink-muted);
    white-space: nowrap;
  }
  td {
    padding: 4px 10px;
    text-align: right;
    border-bottom: 1px solid var(--line);
    white-space: nowrap;
    font-variant-numeric: tabular-nums;
  }
  .l {
    text-align: left;
  }
  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }
  .dim {
    color: var(--ink-muted);
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: var(--hover-bg, var(--panel));
  }
  .chip {
    display: inline-block;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    border: 1px solid;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
    font-size: 13px;
    line-height: 1.6;
    max-width: 90ch;
    display: flex;
    flex-wrap: wrap;
    gap: 10px;
    align-items: center;
  }
  .hint {
    font-size: 11.5px;
    color: var(--ink-muted);
    padding: 6px 12px;
    margin: 0;
  }
  .check {
    display: flex;
    gap: 5px;
    align-items: center;
  }
</style>
