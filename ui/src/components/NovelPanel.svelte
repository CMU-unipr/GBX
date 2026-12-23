<script lang="ts">
  // Transcribed regions outside the annotation: candidate small RNAs,
  // antisense RNAs and UTRs.
  import { app, notify, openHelp, recordPlace, selectRegion, setView, showRecord } from '../lib/store.svelte';
  import { saveText } from '../lib/api';
  import { num, dec, foldWords } from '../lib/format';
  import { rna, conditions, conditionColor, runNovel, type NovelRegion } from '../lib/samples.svelte';
  import HelpButton from './HelpButton.svelte';

  let auto = $state(true);
  let minDepth = $state(100);
  let minLen = $state(100);
  let cls = $state('');

  const done = $derived(rna.samples.filter((s) => s.status === 'done'));
  const conds = $derived(conditions());

  $effect(() => {
    void done.map((s) => s.id + s.condition).join();
    void rna.library;
    void app.settings.geneticCode;
    if (done.length) runNovel(auto ? null : Math.max(0, minDepth), Math.max(32, minLen));
  });

  const res = $derived(rna.novel);
  // compared conditions: the same pair as the Differential expression tab
  const ia = $derived(res ? res.conditions.indexOf(rna.deA) : -1);
  const ib = $derived(res ? res.conditions.indexOf(rna.deB) : -1);

  const CLASS: Record<string, { label: string; tip: string }> = {
    intergenic: { label: 'Intergenic', tip: 'Between genes, not touching them: a candidate small RNA or an unannotated gene' },
    antisense: { label: 'Antisense', tip: 'On the strand opposite to an annotated gene: a candidate antisense RNA' },
    '5utr': { label: '5′ UTR / leader', tip: 'Just upstream of a gene on the same strand: a long 5′ untranslated region, riboswitch or leader' },
    '3utr': { label: '3′ UTR / read-through', tip: 'Just downstream of a gene on the same strand: a 3′ UTR or transcription continuing past the gene' },
    between: { label: 'Between genes (same strand)', tip: 'Touches genes on both sides: probably an operon transcribed through the intergenic region' },
  };

  const list = $derived((res?.regions ?? []).filter((r) => !cls || r.class === cls));
  const counts = $derived.by(() => {
    const c: Record<string, number> = {};
    for (const r of res?.regions ?? []) c[r.class] = (c[r.class] ?? 0) + 1;
    return c;
  });

  function recName(i: number) {
    return app.genome?.records[i]?.name ?? String(i);
  }
  function context(r: NovelRegion): string {
    const ov = r.overlaps.length ? `; overlaps ${r.overlaps.join(', ')}` : '';
    return contextCore(r) + ov;
  }
  function contextCore(r: NovelRegion): string {
    if (r.class === 'antisense' && r.opposite) return `opposite to ${r.opposite}`;
    if ((r.class === '5utr' || r.class === '3utr' || r.class === 'between') && r.adjacent) return `${r.class === '5utr' ? 'upstream of' : r.class === '3utr' ? 'downstream of' : 'next to'} ${r.adjacent}`;
    const l = r.left ? `${r.left[0]} (${num(r.left[1])} bp)` : 'contig start';
    const rt = r.right ? `${r.right[0]} (${num(r.right[1])} bp)` : 'contig end';
    return `between ${l} and ${rt}`;
  }
  function lfc(r: NovelRegion) {
    if (ia < 0 || ib < 0) return NaN;
    return Math.log2((r.byCondition[ib] + 1) / (r.byCondition[ia] + 1));
  }
  const fd = (v: number) => (v >= 100 ? num(Math.round(v)) : dec(v, 1));

  function open(r: NovelRegion) {
    const pad = Math.max(300, (r.end - r.start) * 2);
    if (app.record !== r.record) showRecord(r.record, Math.max(0, r.start - pad), r.end + pad);
    else setView(r.start - pad, r.end + pad);
    selectRegion(r.start, r.end, { kind: r.class === 'intergenic' || r.class === 'antisense' ? 'ncRNA' : 'misc_feature', strand: r.strand || 1 });
    app.lensCenter = Math.floor((r.start + r.end) / 2);
    recordPlace();
  }

  function base() {
    return (app.genome?.name ?? 'genome').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  }
  async function exportAs(kind: 'gff' | 'bed' | 'csv') {
    if (!res) return;
    const st = (r: NovelRegion) => (r.strand > 0 ? '+' : r.strand < 0 ? '-' : '.');
    let text = '';
    if (kind === 'gff') {
      text = '##gff-version 3\n' + list.map((r, i) => `${recName(r.record)}\tGBX\ttranscribed_region\t${r.start + 1}\t${r.end}\t${r.depth.toFixed(2)}\t${st(r)}\t.\tID=gbx_tr_${String(i + 1).padStart(4, '0')};class=${r.class};mean_depth_per_million=${r.depth.toFixed(2)};longest_orf_aa=${r.longestOrf}${r.opposite ? `;antisense_to=${r.opposite}` : ''}`).join('\n') + '\n';
    } else if (kind === 'bed') {
      text = list.map((r, i) => `${recName(r.record)}\t${r.start}\t${r.end}\tgbx_tr_${String(i + 1).padStart(4, '0')}_${r.class}\t${Math.min(1000, Math.round(r.depth))}\t${st(r)}`).join('\n') + '\n';
    } else {
      const head = ['contig', 'start', 'end', 'strand', 'length', 'class', 'mean_depth_per_million', ...res.conditions.map((c) => `depth_${c}`), 'longest_orf_aa', 'context'];
      const esc = (s: string) => (/[",\n]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);
      text = [head.join(','), ...list.map((r) => [recName(r.record), r.start + 1, r.end, st(r), r.end - r.start, r.class, r.depth.toFixed(2), ...r.byCondition.map((v) => v.toFixed(2)), r.longestOrf, context(r)].map((x) => esc(String(x))).join(','))].join('\n') + '\n';
    }
    const ext = kind === 'gff' ? 'gff3' : kind;
    if (await saveText(`${base()}_unannotated_transcripts.${ext}`, text, ext, kind.toUpperCase())) notify(`Exported ${num(list.length)} regions`);
  }
</script>

<section class="nv" aria-label="Unannotated transcripts">
  <details class="caveat">
    <summary><b>⚠ Warning: calculated by the program, not observed in the lab. Some results are wrong.</b><u>Read why</u></summary>
    <ul>
      <li><b>How they are obtained.</b> GBX marks the regions without annotated genes where RNA-seq reads pile up.</li>
      <li><b>Why they can be wrong.</b> Such a region can be a new transcript, but also the tail of a neighbouring gene, a fragment of a processed RNA, or noise; its ends are approximate.</li>
      <li><b>What to do.</b> Use the list to decide what to check. Confirm a candidate (Northern blot, RT-PCR, dRNA-seq) before you call it a new transcript.</li>
      <li><b>How to report them.</b> Write "predicted" or "putative", and cite the method.</li>
    </ul>
    <button class="linkish" onclick={() => openHelp('unannotated')}>More in the guide</button> · <button class="linkish" onclick={() => openHelp('references')}>Methods and references</button>
  </details>
  {#if !done.length}
    <p class="none">
      Add BAM files in the Samples tab: GBX will look for RNA made from regions that have no annotated gene, such as small regulatory RNAs, antisense RNAs and long UTRs.
      <HelpButton id="unannotated" label="What are unannotated transcripts?" />
    </p>
  {:else}
    <div class="toolbar">
      <label class="check" title="Threshold chosen from the background level of the samples">
        <input type="checkbox" bind:checked={auto} /> Automatic threshold
      </label>
      {#if !auto}
        <label>Min depth <input type="number" min="0" step="10" bind:value={minDepth} /> <span class="dim">per million reads</span></label>
      {/if}
      <label>Min length <input type="number" min="32" step="10" bind:value={minLen} /> bp</label>
      <select bind:value={cls} aria-label="Class">
        <option value="">All classes</option>
        {#each Object.entries(CLASS) as [k, v] (k)}<option value={k}>{v.label}{counts[k] ? ` (${counts[k]})` : ''}</option>{/each}
      </select>
      {#if rna.novelBusy}<span class="dim">searching…</span>{/if}
      <span class="sp"></span>
      <button onclick={() => exportAs('gff')} disabled={!list.length} title="GFF3, to load in other tools or add to an annotation">GFF3</button>
      <button onclick={() => exportAs('bed')} disabled={!list.length}>BED</button>
      <button onclick={() => exportAs('csv')} disabled={!list.length}>CSV</button>
      <HelpButton id="unannotated" label="How is this found?" />
    </div>
    {#if res}
      <div class="summary">
        <p class="big">
          <strong>{num(res.totalFound)}</strong> regions are transcribed outside the annotation{#if res.totalFound}:
            {#each Object.entries(counts) as [k, n], i (k)}{i ? ', ' : ''}{n} {CLASS[k].label.toLowerCase()}{/each}{/if}.
        </p>
        <p>
          Mean depth at least {fd(res.threshold)} per million reads{res.autoThreshold ? `, chosen automatically (5× the typical depth outside genes, ${fd(res.background)})` : ''}, at least {num(res.minLen)} bp, averaged over {done.length} samples.
          {#if !res.stranded}<span class="warn">The library is unstranded: antisense RNAs cannot be told apart from the gene on the other strand, so only regions without any gene are reported.</span>{/if}
          Click a row to see it in the view; its sequence is selected so you can copy it.
        </p>
      </div>
      <div class="scroll">
        <table>
          <thead>
            <tr>
              <th class="l">Location</th>
              <th>Length</th>
              <th class="l">Class</th>
              <th title="Mean depth per million reads, all samples">Depth</th>
              {#each res.conditions as c (c)}<th title="Mean depth in {c}"><i style:background={conditionColor(c)}></i>{c}</th>{/each}
              {#if ia >= 0 && ib >= 0}<th title="Exploratory log2 fold change {rna.deB} vs {rna.deA} of the mean depth">log2FC</th>{/if}
              <th title="Longest open reading frame on the transcript strand (amino acids). Small RNAs usually have none longer than ~50 aa.">ORF</th>
              <th class="l">Context</th>
            </tr>
          </thead>
          <tbody>
            {#each list as r, i (i)}
              {@const l = lfc(r)}
              <tr onclick={() => open(r)} class:sel={app.region && app.region.record === r.record && app.region.start === r.start && app.region.end === r.end}>
                <td class="l mono">{recName(r.record)}:{num(r.start + 1)}–{num(r.end)} {r.strand > 0 ? '(+)' : r.strand < 0 ? '(−)' : ''}</td>
                <td>{num(r.end - r.start)}</td>
                <td class="l" title={CLASS[r.class].tip}><span class="chip c-{r.class}">{CLASS[r.class].label}</span></td>
                <td>{fd(r.depth)}</td>
                {#each r.byCondition as v, j (j)}<td>{fd(v)}</td>{/each}
                {#if ia >= 0 && ib >= 0}<td class:up={l >= 1} class:down={l <= -1} title={foldWords(l, rna.deB)}>{dec(l)}</td>{/if}
                <td class:big={r.longestOrf >= 50} title={r.longestOrf >= 50 ? 'May encode a small protein' : ''}>{r.longestOrf} aa</td>
                <td class="l ell" title={context(r)}>{context(r)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if !list.length}<p class="none small">No region at this threshold. Lower the minimum depth or length to see weaker signals.</p>{/if}
        {#if res.totalFound > res.regions.length}<p class="hint">Showing the {num(res.regions.length)} deepest of {num(res.totalFound)} regions: raise the threshold to focus on the strongest.</p>{/if}
      </div>
    {/if}
  {/if}
</section>

<style>
  .nv {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
    background: var(--surface);
  }
  .toolbar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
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
    width: 74px;
  }
  .sp {
    flex: 1;
  }
  .dim {
    color: var(--ink-muted);
  }
  .summary {
    padding: 8px 14px;
    border-bottom: 1px solid var(--line);
    font-size: 12.5px;
    line-height: 1.45;
  }
  .summary p {
    margin: 0 0 3px;
    max-width: 120ch;
  }
  .summary .big {
    font-size: 15px;
  }
  .warn {
    color: var(--warn, #b26b00);
  }
  .scroll {
    flex: 1 0 auto;
    min-height: 110px;
    max-height: 100%;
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
    padding: 6px 10px;
    font-size: 12px;
    color: var(--ink-muted);
    white-space: nowrap;
  }
  th i {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 4px;
    margin-right: 5px;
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
  .ell {
    max-width: 340px;
    overflow: hidden;
    text-overflow: ellipsis;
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
  .chip {
    display: inline-block;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    border: 1px solid var(--line);
  }
  .chip.c-intergenic {
    color: #7c5cc4;
    border-color: #7c5cc4;
  }
  .chip.c-antisense {
    color: #c2417a;
    border-color: #c2417a;
  }
  .chip.c-5utr,
  .chip.c-3utr,
  .chip.c-between {
    color: #3a6ea5;
    border-color: #3a6ea5;
  }
  td.up {
    color: #c0392b;
    font-weight: 600;
  }
  td.down {
    color: #2563a8;
    font-weight: 600;
  }
  td.big {
    font-weight: 700;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
    font-size: 13px;
    line-height: 1.5;
    max-width: 90ch;
  }
  .none.small {
    padding: 10px 14px;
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
  .caveat { margin: 0; padding: 4px 10px; font-size: 12px; line-height: 1.4; background: color-mix(in srgb, #d98a00 13%, transparent); border-bottom: 1px solid color-mix(in srgb, #d98a00 38%, transparent); }
  .caveat summary { cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .caveat[open] summary { white-space: normal; }
  .caveat summary u { color: var(--accent); margin-left: 4px; }
  .caveat ul { margin: 4px 0 2px; padding-left: 18px; }
  .caveat[open] { max-height: 45%; overflow: auto; }
  .linkish { background: none; border: 0; padding: 0; min-height: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
</style>
