<script lang="ts">
  // Codon usage (RSCU, CAI, ENC, GC3) and open reading frames missing from the annotation.
  import { app, focusFeature, notify, recordPlace, selectRegion, setView, showRecord } from '../lib/store.svelte';
  import { call, saveText } from '../lib/api';
  import { num, dec } from '../lib/format';
  import { rna } from '../lib/samples.svelte';
  import { exportPlot, slug } from '../lib/figure';
  import HelpButton from './HelpButton.svelte';

  interface GeneC { id: number; label: string; product: string; record: number; start: number; end: number; codons: number; gc: number; gc3: number; cai: number; enc: number; reference: boolean; atypical: boolean }
  interface CodonRow { codon: string; aa: string; count: number; perThousand: number; rscu: number; w: number }
  interface Usage { table: number; genes: GeneC[]; codons: CodonRow[]; referenceSet: string; referenceCount: number; meanGc3: number; sdGc3: number; meanCai: number; sdCai: number; meanEnc: number }
  interface Orf { record: number; start: number; end: number; strand: number; frame: number; lengthAa: number; startCodon: string; class: string; overlaps: string | null; rbs: string; rbsScore: number; gc3: number; depth: number | null; codingScore: number; codingPercentile: number; protein: string }

  type Sub = 'genes' | 'table' | 'plot' | 'orfs';
  let sub = $state<Sub>('genes');
  let usage = $state<Usage | null>(null);
  let usageKey = '';
  let orfs = $state<{ orfs: Orf[]; total: number; scoreAuc: number | null; annotatedScored: number } | null>(null);
  let orfKey = '';
  let minAa = $state(100);
  let busy = $state(false);
  let text = $state('');
  let onlyAtypical = $state(false);
  let sortKey = $state<keyof GeneC>('cai');
  let sortDir = $state(-1);
  let svgEl = $state<SVGSVGElement>();
  let plotKind = $state<'cai' | 'enc'>('enc');

  $effect(() => {
    const g = app.genome;
    if (!g) return;
    const key = `${g.id}:${app.version}:${app.settings.geneticCode}`;
    if (key === usageKey) return;
    usageKey = key;
    call<Usage>('codon_usage', { genomeId: g.id, geneticCode: app.settings.geneticCode }).then((u) => (usage = u)).catch((e) => notify(`Codon usage: ${e}`, 'error'));
  });
  $effect(() => {
    const g = app.genome;
    if (!g || sub !== 'orfs') return;
    const done = rna.samples.filter((s) => s.status === 'done');
    const key = `${g.id}:${app.version}:${app.settings.geneticCode}:${minAa}:${done.map((s) => s.id).join(',')}:${rna.library}`;
    if (key === orfKey) return;
    orfKey = key;
    busy = true;
    call<{ orfs: Orf[]; total: number; scoreAuc: number | null; annotatedScored: number }>('find_orfs', { genomeId: g.id, geneticCode: app.settings.geneticCode, minAa: Math.max(30, minAa), sampleIds: done.map((s) => s.id), library: rna.library })
      .then((r) => (orfs = r))
      .catch((e) => notify(`ORFs: ${e}`, 'error'))
      .finally(() => (busy = false));
  });

  const rec = (i: number) => app.genome?.records[i]?.name ?? String(i);
  const genes = $derived.by(() => {
    if (!usage) return [];
    const q = text.trim().toLowerCase();
    let l = usage.genes.filter((x) => (!onlyAtypical || x.atypical) && (!q || x.label.toLowerCase().includes(q) || x.product.toLowerCase().includes(q)));
    const k = sortKey;
    l = [...l].sort((a, b) => {
      const x = a[k], y = b[k];
      return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y), 'en', { numeric: true })) * sortDir;
    });
    return l;
  });
  function sortBy(k: keyof GeneC) {
    if (sortKey === k) sortDir = -sortDir;
    else {
      sortKey = k;
      sortDir = k === 'label' || k === 'product' ? 1 : -1;
    }
  }
  const arrow = (k: string) => (sortKey === k ? (sortDir === 1 ? ' ↑' : ' ↓') : '');
  const atypicalN = $derived(usage?.genes.filter((x) => x.atypical).length ?? 0);

  function openGene(x: { id: number; record: number; start: number; end: number }) {
    focusFeature(x);
    recordPlace();
  }
  function openOrf(o: Orf) {
    const pad = Math.max(300, (o.end - o.start) * 0.6);
    if (app.record !== o.record) showRecord(o.record, Math.max(0, o.start - pad), o.end + pad);
    else setView(o.start - pad, o.end + pad);
    selectRegion(o.start, o.end, { kind: 'CDS', strand: o.strand });
    app.lensCenter = o.strand > 0 ? o.start + 30 : o.end - 30;
    recordPlace();
  }

  // codon table grouped by amino acid
  const AA_NAMES: Record<string, string> = { A: 'Ala', R: 'Arg', N: 'Asn', D: 'Asp', C: 'Cys', Q: 'Gln', E: 'Glu', G: 'Gly', H: 'His', I: 'Ile', L: 'Leu', K: 'Lys', M: 'Met', F: 'Phe', P: 'Pro', S: 'Ser', T: 'Thr', W: 'Trp', Y: 'Tyr', V: 'Val', '*': 'Stop' };
  const groups = $derived.by(() => {
    if (!usage) return [];
    const m = new Map<string, CodonRow[]>();
    for (const c of usage.codons) m.set(c.aa, [...(m.get(c.aa) ?? []), c]);
    return [...m.entries()].sort((a, b) => (a[0] === '*' ? 1 : b[0] === '*' ? -1 : AA_NAMES[a[0]].localeCompare(AA_NAMES[b[0]])));
  });
  function rscuColor(r: number) {
    const t = Math.max(-1, Math.min(1, Math.log2(Math.max(r, 0.05))));
    return t >= 0 ? `rgba(214, 75, 58, ${0.12 + t * 0.6})` : `rgba(47, 115, 192, ${0.12 - t * 0.6})`;
  }

  // plot: ENC vs GC3 (Wright) or CAI vs GC3
  const PW = 560, PH = 360, M = { l: 46, r: 14, t: 14, b: 40 };
  const pts = $derived.by(() => {
    if (!usage) return [];
    const w = PW - M.l - M.r, h = PH - M.t - M.b;
    const yv = (x: GeneC) => (plotKind === 'enc' ? x.enc : x.cai);
    const [y0, y1] = plotKind === 'enc' ? [20, 61] : [Math.max(0, Math.min(...usage.genes.map((x) => x.cai)) - 0.05), Math.min(1, Math.max(...usage.genes.map((x) => x.cai)) + 0.05)];
    return usage.genes.map((x) => ({ x, px: M.l + x.gc3 * w, py: M.t + h - ((yv(x) - y0) / (y1 - y0)) * h, y0, y1 }));
  });
  const wright = $derived.by(() => {
    const w = PW - M.l - M.r, h = PH - M.t - M.b;
    const pts: string[] = [];
    for (let i = 0; i <= 100; i++) {
      const s = i / 100;
      const e = Math.min(61, 2 + s + 29 / (s * s + (1 - s) * (1 - s)));
      pts.push(`${M.l + s * w},${M.t + h - ((e - 20) / 41) * h}`);
    }
    return pts.join(' ');
  });
  let hover = $state<GeneC | null>(null);

  async function exportCsv() {
    if (sub === 'orfs' && orfs) {
      const lines = ['contig,start,end,strand,frame,length_aa,start_codon,class,overlaps,rbs,rbs_matches,gc3,depth_per_million,coding_score,coding_percentile,protein', ...orfs.orfs.map((o) => [rec(o.record), o.start + 1, o.end, o.strand > 0 ? '+' : '-', o.frame, o.lengthAa, o.startCodon, o.class, o.overlaps ?? '', o.rbs, o.rbsScore, o.gc3.toFixed(3), o.depth?.toFixed(2) ?? '', o.codingScore.toFixed(3), o.codingPercentile.toFixed(2), o.protein].join(','))];
      if (await saveText(`${slug(app.genome?.name ?? 'genome')}_unannotated_ORFs.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${orfs.orfs.length} ORFs`);
      return;
    }
    if (!usage) return;
    if (sub === 'table') {
      const lines = ['codon,amino_acid,count,per_thousand,RSCU,w', ...usage.codons.map((c) => `${c.codon},${c.aa},${c.count},${c.perThousand.toFixed(2)},${c.rscu.toFixed(3)},${c.w.toFixed(3)}`)];
      if (await saveText(`${slug(app.genome?.name ?? 'genome')}_codon_usage.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify('Exported the codon usage table');
      return;
    }
    const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
    const lines = ['gene_id,product,contig,start,end,codons,GC,GC3,CAI,ENC,reference_set,atypical', ...usage.genes.map((x) => [x.label, esc(x.product), rec(x.record), x.start + 1, x.end, x.codons, x.gc.toFixed(3), x.gc3.toFixed(3), x.cai.toFixed(3), x.enc.toFixed(1), x.reference, x.atypical].join(','))];
    if (await saveText(`${slug(app.genome?.name ?? 'genome')}_gene_codon_usage.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${usage.genes.length} genes`);
  }
</script>

<section class="cp" aria-label="Codons and ORFs">
  <div class="toolbar">
    <div class="subs" role="tablist">
      {#each [['genes', 'Codon use per gene'], ['table', 'Codon table'], ['plot', 'Plot'], ['orfs', 'Unannotated ORFs']] as [id, l] (id)}
        <button role="tab" aria-selected={sub === id} class:on={sub === id} onclick={() => (sub = id as Sub)}>{l}</button>
      {/each}
    </div>
    <span class="sp"></span>
    {#if sub === 'genes'}
      <input type="search" placeholder="Filter genes" bind:value={text} aria-label="Filter genes" />
      <label class="check"><input type="checkbox" bind:checked={onlyAtypical} /> Only atypical ({atypicalN})</label>
    {:else if sub === 'orfs'}
      <label>Minimum length <input type="number" min="30" step="10" bind:value={minAa} /> aa</label>
      {#if busy}<span class="dim">searching…</span>{/if}
    {:else if sub === 'plot'}
      <select bind:value={plotKind} aria-label="Plot">
        <option value="enc">ENC vs GC3 (Wright plot)</option>
        <option value="cai">CAI vs GC3</option>
      </select>
      <button onclick={() => exportPlot(svgEl, `${slug(app.genome?.name ?? 'genome')}_${plotKind}_vs_GC3`, 'svg')}>SVG</button>
      <button onclick={() => exportPlot(svgEl, `${slug(app.genome?.name ?? 'genome')}_${plotKind}_vs_GC3`, 'png')}>PNG</button>
    {/if}
    {#if sub !== 'plot'}<button onclick={exportCsv} disabled={!usage}>Export CSV</button>{/if}
    <HelpButton id={sub === 'orfs' ? 'orfs' : 'codon-usage'} label={sub === 'orfs' ? 'What is an ORF?' : 'What do these numbers mean?'} />
  </div>

  {#if !usage}
    <p class="none">Computing codon usage…</p>
  {:else if sub === 'genes'}
    <p class="summary">
      {num(usage.genes.length)} protein-coding genes (genetic code {usage.table}). Mean GC3 {dec(usage.meanGc3 * 100, 1)}%, mean CAI {dec(usage.meanCai, 3)} (reference: {usage.referenceSet}, {usage.referenceCount} genes), mean ENC {dec(usage.meanEnc, 1)}.
      <strong>{atypicalN}</strong> genes have an atypical codon usage (GC3 more than 2 SD from the mean, or CAI more than 2 SD below it): candidates for horizontally acquired genes, or simply very lowly expressed genes.
    </p>
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th class="l"><button onclick={() => sortBy('label')}>Gene{arrow('label')}</button></th>
            <th class="l"><button onclick={() => sortBy('product')}>Product{arrow('product')}</button></th>
            <th><button onclick={() => sortBy('codons')}>Codons{arrow('codons')}</button></th>
            <th><button onclick={() => sortBy('gc')} title="GC content of the gene">GC{arrow('gc')}</button></th>
            <th><button onclick={() => sortBy('gc3')} title="GC at the third codon position">GC3{arrow('gc3')}</button></th>
            <th><button onclick={() => sortBy('cai')} title="Codon adaptation index, 0–1: similarity to the codon usage of highly expressed genes">CAI{arrow('cai')}</button></th>
            <th><button onclick={() => sortBy('enc')} title="Effective number of codons, 20 (one codon per amino acid) to 61 (no preference)">ENC{arrow('enc')}</button></th>
            <th class="l">Notes</th>
          </tr>
        </thead>
        <tbody>
          {#each genes as x (x.id)}
            <tr onclick={() => openGene(x)} class:sel={x.id === app.selected}>
              <td class="l"><b>{x.label}</b></td>
              <td class="l ell" title={x.product}>{x.product}</td>
              <td>{num(x.codons)}</td>
              <td>{dec(x.gc * 100, 1)}%</td>
              <td>{dec(x.gc3 * 100, 1)}%</td>
              <td>{dec(x.cai, 3)}</td>
              <td>{dec(x.enc, 1)}</td>
              <td class="l">{#if x.reference}<span class="chip ref" title="Used as the reference of highly expressed genes for CAI">reference</span>{/if}{#if x.atypical}<span class="chip aty">atypical</span>{/if}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else if sub === 'table'}
    <p class="summary">
      Codon usage of all {num(usage.genes.length)} genes. <b>RSCU</b> (relative synonymous codon usage) is 1 when a codon is used as often as its synonyms; above 1 (red) it is preferred, below 1 (blue) avoided. <b>w</b> is the relative adaptiveness in the reference set ({usage.referenceSet}), used to compute CAI.
    </p>
    <div class="scroll grid">
      {#each groups as [aa, rows] (aa)}
        <div class="aa">
          <h5>{AA_NAMES[aa] ?? aa} <span>{aa}</span></h5>
          {#each rows as c (c.codon)}
            <div class="cod" style:background={rscuColor(c.rscu)} title="{c.codon}: {num(c.count)} codons, {dec(c.perThousand, 1)} per thousand, RSCU {dec(c.rscu, 2)}, w {dec(c.w, 2)}">
              <span class="mono">{c.codon}</span><span>{dec(c.rscu, 2)}</span><span class="dim">{dec(c.perThousand, 1)}‰</span>
            </div>
          {/each}
        </div>
      {/each}
    </div>
  {:else if sub === 'plot'}
    <div class="plotwrap">
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <svg bind:this={svgEl} viewBox="0 0 {PW} {PH}" role="img" aria-label="Codon usage plot" onmouseleave={() => (hover = null)}>
        {#if pts.length}
          {@const y0 = pts[0].y0}
          {@const y1 = pts[0].y1}
          <line class="ax" x1={M.l} x2={PW - M.r} y1={PH - M.b} y2={PH - M.b} />
          <line class="ax" x1={M.l} x2={M.l} y1={M.t} y2={PH - M.b} />
          {#each [0, 0.25, 0.5, 0.75, 1] as t (t)}
            <text class="tick" x={M.l + t * (PW - M.l - M.r)} y={PH - M.b + 14} text-anchor="middle">{t * 100}%</text>
          {/each}
          {#each [0, 0.5, 1] as t (t)}
            <text class="tick" x={M.l - 6} y={M.t + (1 - t) * (PH - M.t - M.b) + 3} text-anchor="end">{dec(y0 + t * (y1 - y0), plotKind === 'enc' ? 0 : 2)}</text>
          {/each}
          {#if plotKind === 'enc'}<polyline class="wright" points={wright} />{/if}
          {#each pts as p (p.x.id)}
            <circle cx={p.px} cy={p.py} r={p.x.reference ? 3.6 : 2.6} class:ref={p.x.reference} class:aty={p.x.atypical} onmouseenter={() => (hover = p.x)} onclick={() => openGene(p.x)} role="button" tabindex="-1" onkeydown={() => {}} />
          {/each}
          <text class="axl" x={(PW + M.l) / 2} y={PH - 6} text-anchor="middle">GC at the third codon position (GC3)</text>
          <text class="axl" transform="translate(12 {(PH - M.b + M.t) / 2}) rotate(-90)" text-anchor="middle">{plotKind === 'enc' ? 'Effective number of codons (ENC)' : 'Codon adaptation index (CAI)'}</text>
        {/if}
      </svg>
      <div class="side">
        {#if hover}
          <p><b>{hover.label}</b><br />{hover.product}<br />GC3 {dec(hover.gc3 * 100, 1)}% · CAI {dec(hover.cai, 3)} · ENC {dec(hover.enc, 1)}</p>
        {/if}
        <p class="dim">
          {#if plotKind === 'enc'}
            The curve is the ENC expected if codon choice depended only on GC content (mutation bias). Genes well below the curve are under selection for translation efficiency, usually highly expressed genes (orange: ribosomal proteins).
          {:else}
            Highly expressed genes (orange: ribosomal proteins) have high CAI. Red points are atypical genes: possible horizontal transfer.
          {/if}
          Click a point to open the gene.
        </p>
      </div>
    </div>
  {:else}
    {#if orfs}
      <p class="summary">
        <strong>{num(orfs.total)}</strong> open reading frames of at least {minAa} codons (start ATG, GTG or TTG to stop) that do not end at the stop codon of an annotated CDS{orfs.total > orfs.orfs.length ? `; the ${num(orfs.orfs.length)} with the best coding score are listed` : ''}, sorted by coding score.
        {#if orfs.scoreAuc !== null}The coding score tells this genome's {num(orfs.annotatedScored)} annotated genes from ORFs hidden in other frames of genes with an accuracy (AUC) of <strong>{dec(orfs.scoreAuc, 2)}</strong> (0.5 = no better than chance, 1 = perfect).{/if}
        Long ORFs arise rarely by chance, especially in GC-rich genomes; candidates are stronger with a Shine–Dalgarno site, a GC3 similar to real genes ({dec(usage.meanGc3 * 100, 0)}%) and RNA-seq coverage on their strand. Most ORFs overlapping a gene on the same strand are shadows of the real gene in another frame.
      </p>
      <div class="scroll">
        <table>
          <thead><tr><th class="l">Location</th><th>Frame</th><th>Length</th><th class="l">Start</th><th class="l">Relation</th><th title="Coding score as a percentile of the annotated genes: 50% = scores like a typical gene, below 10% = unlike real genes">Coding</th><th class="l" title="Shine–Dalgarno site (matches to AGGAGG)">RBS</th><th>GC3</th>{#if orfs.orfs.some((o) => o.depth !== null)}<th title="Mean RNA-seq depth on the ORF strand, per million reads">RNA</th>{/if}<th class="l">Protein (start)</th></tr></thead>
          <tbody>
            {#each orfs.orfs as o, i (i)}
              <tr onclick={() => openOrf(o)}>
                <td class="l mono">{rec(o.record)}:{num(o.start + 1)}–{num(o.end)} ({o.strand > 0 ? '+' : '−'})</td>
                <td>{o.frame > 0 ? `+${o.frame}` : `−${-o.frame}`}</td>
                <td>{num(o.lengthAa)} aa</td>
                <td class="l mono">{o.startCodon}</td>
                <td class="l">{o.class === 'intergenic' ? 'intergenic' : o.class === 'antisense' ? `antisense to ${o.overlaps}` : `inside ${o.overlaps}, other frame`}</td>
                <td class:good={o.codingPercentile >= 0.25} class:off={o.codingPercentile < 0.05} title="score {dec(o.codingScore, 3)} per codon">{dec(o.codingPercentile * 100, 0)}%</td>
                <td class="l mono" class:good={o.rbsScore >= 5}>{o.rbs || '—'}</td>
                <td class:off={Math.abs(o.gc3 - usage.meanGc3) > 2 * usage.sdGc3}>{dec(o.gc3 * 100, 0)}%</td>
                {#if orfs.orfs.some((x) => x.depth !== null)}<td>{o.depth === null ? '' : dec(o.depth, 0)}</td>{/if}
                <td class="l mono ell" title={o.protein}>{o.protein.slice(0, 30)}…</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {:else}
      <p class="none">Searching…</p>
    {/if}
  {/if}
</section>

<style>
  .cp {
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
    padding: 6px 10px;
    border-bottom: 1px solid var(--line);
    flex-wrap: wrap;
    font-size: 12.5px;
  }
  .toolbar label {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .toolbar input[type='number'] {
    width: 70px;
  }
  .toolbar input[type='search'] {
    width: 160px;
  }
  .subs {
    display: flex;
    gap: 4px;
  }
  .subs button {
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
  }
  .subs button.on {
    background: var(--selected-bg);
    font-weight: 700;
    border-color: var(--accent);
  }
  .sp {
    flex: 1;
  }
  .summary {
    margin: 0;
    padding: 8px 14px;
    font-size: 12.5px;
    line-height: 1.5;
    max-width: 130ch;
    border-bottom: 1px solid var(--line);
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
    padding: 0 10px;
    font-size: 12px;
    color: var(--ink-muted);
    white-space: nowrap;
    height: 26px;
  }
  th button {
    border: none;
    background: none;
    padding: 0;
    height: 26px;
    font-size: 12px;
    font-weight: 700;
    color: var(--ink-muted);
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
  .ell {
    max-width: 320px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }
  tbody tr {
    cursor: pointer;
  }
  tbody tr:hover {
    background: var(--hover-bg, var(--panel));
  }
  tr.sel {
    background: var(--selected-bg);
  }
  .chip {
    display: inline-block;
    padding: 0 6px;
    margin-right: 4px;
    border-radius: 9px;
    font-size: 11.5px;
    font-weight: 600;
    border: 1px solid;
  }
  .chip.ref {
    color: #d9822b;
  }
  .chip.aty {
    color: #c0392b;
  }
  td.good {
    color: #2e9d5b;
    font-weight: 700;
  }
  td.off {
    color: #c0392b;
  }
  .dim {
    color: var(--ink-muted);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
    gap: 8px;
    padding: 10px 14px;
    align-content: start;
  }
  .aa h5 {
    margin: 0 0 3px;
    font-size: 12px;
  }
  .aa h5 span {
    color: var(--ink-muted);
    font-weight: 400;
  }
  .cod {
    display: grid;
    grid-template-columns: 40px 1fr auto;
    gap: 6px;
    font-size: 11.5px;
    padding: 2px 6px;
    border-radius: 4px;
    margin-bottom: 2px;
    font-variant-numeric: tabular-nums;
  }
  .plotwrap {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 620px) minmax(200px, 1fr);
    gap: 14px;
    padding: 8px 14px;
    overflow: auto;
  }
  svg {
    width: 100%;
    height: auto;
    max-height: 100%;
  }
  .ax {
    stroke: var(--line);
  }
  .tick,
  .axl {
    font-size: 11.5px;
    fill: var(--ink-muted);
  }
  .wright {
    fill: none;
    stroke: var(--ink-muted);
    stroke-dasharray: 4 3;
  }
  circle {
    fill: var(--accent);
    opacity: 0.55;
    cursor: pointer;
  }
  circle.ref {
    fill: #d9822b;
    opacity: 0.95;
  }
  circle.aty {
    fill: #c0392b;
    opacity: 0.9;
  }
  .side {
    font-size: 12.5px;
    line-height: 1.5;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
  }
</style>
