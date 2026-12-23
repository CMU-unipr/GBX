<script lang="ts">
  // Operons, promoters, ribosome binding sites, terminators and motif search.
  import { app, focusFeature, notify, openHelp, recordPlace, selectRegion, setView, showRecord } from '../lib/store.svelte';
  import { saveText, saveXlsx } from '../lib/api';
  import { refLines } from '../lib/references';
  import { num, dec } from '../lib/format';
  import { rna } from '../lib/samples.svelte';
  import { pred, currentPredictions, runPredictions, runMotif, runMatrix, type PGene } from '../lib/predict.svelte';
  import { untrack } from 'svelte';
  import HelpButton from './HelpButton.svelte';
  import RegulationLocus from './RegulationLocus.svelte';

  type Sub = 'locus' | 'units' | 'operons' | 'promoters' | 'rbs' | 'terminators' | 'motif';
  let sub = $state<Sub>('locus');
  let text = $state('');
  let pattern = $state('TTGACA');
  let mism = $state(0);
  let sitesText = $state('');
  let minScore = $state(80);
  const siteList = $derived(sitesText.split(/\r?\n/).map((x) => x.replace(/^>.*$/, '').replace(/[^A-Za-z]/g, '')).filter(Boolean));

  $effect(() => {
    void app.genome?.id;
    void app.version;
    void rna.samples.map((s) => s.id + s.status).join();
    void rna.library;
    void rna.countRevision;
    if (app.genome) untrack(() => void runPredictions());
  });

  const d = $derived(currentPredictions());
  const G = $derived(d?.genes ?? []);
  const rec = (i: number) => app.genome?.records[i]?.name ?? String(i);
  const str = (s: number) => (s > 0 ? '+' : s < 0 ? '−' : '');

  function go(record: number, start: number, end: number, gene?: PGene) {
    const pad = Math.max(200, (end - start) * 1.5);
    if (app.record !== record) showRecord(record, Math.max(0, start - pad), end + pad);
    else setView(start - pad, end + pad);
    if (gene) focusFeature({ id: gene.id, record: gene.record, start: Math.max(0, start - pad), end: end + pad, strand: gene.strand });
    else selectRegion(start, end);
    app.lensCenter = Math.floor((start + end) / 2);
    recordPlace();
  }
  function goRegion(record: number, start: number, end: number, hint?: { kind?: string; strand?: number; regClass?: string }) {
    const pad = Math.max(150, (end - start) * 3);
    if (app.record !== record) showRecord(record, Math.max(0, start - pad), end + pad);
    else setView(start - pad, end + pad);
    selectRegion(start, end, hint);
    app.lensCenter = Math.floor((start + end) / 2);
    recordPlace();
  }

  const q = $derived(text.trim().toLowerCase());
  const has = (lbl: string) => !q || lbl.toLowerCase().includes(q);

  const units = $derived((d?.units ?? []).filter((u) => u.genes.some((i) => has(G[i].label))));
  const withEnds = $derived((d?.units ?? []).filter((u) => u.txStart !== null).length);
  const utr = (v: number | null, open: boolean) => (v === null ? '—' : `${open ? '≥ ' : ''}${num(v)} bp`);
  async function exportXlsx() {
    if (!d) return;
    const lab = (i: number) => G[i].label, loc = (r: number, a: number, b: number, s: number) => `${rec(r)}:${a + 1}-${b} (${s > 0 ? '+' : '-'})`;
    const u = d.units.map((x, i) => [`TU${i + 1}`, x.genes.length, x.genes.map(lab).join(', '), rec(x.record), x.strand > 0 ? '+' : '-', x.start + 1, x.end, x.txStart === null ? null : x.txStart + 1, x.txEnd, x.utr5, x.utr3, x.open5 ? 'reaches the limit of the search' : '', x.open3 ? 'reaches the limit of the search' : '', x.depth === null ? null : +x.depth.toFixed(3)]);
    const ok = await saveXlsx(`${base()}_transcription_and_signals.xlsx`, 'Transcription units', ['Unit', 'Genes', 'Gene list (5′ to 3′ on + strand, genome order)', 'Sequence', 'Strand', 'First gene starts', 'Last gene ends', 'Transcript from (RNA-seq)', 'Transcript to (RNA-seq)', "5′ UTR (bp)", "3′ UTR (bp)", "5′ end note", "3′ end note", 'Coverage of the genes (per million fragments)'], u, [
      ['Operons', ['Genes', 'Gene list', 'Location', 'Size (bp)', 'Evidence'], d.operons.map((o) => [o.genes.length, o.genes.map(lab).join(', '), loc(o.record, o.start, o.end, o.strand), o.end - o.start, o.evidence])],
      ['Gene pairs', ['Left gene', 'Right gene', 'Gap (bp)', 'RNA in gap (% of weaker gene)', 'Terminator between', 'Same operon', 'Why'], d.links.map((l) => [lab(l.left), lab(l.right), l.distance, l.rnaRatio === null ? null : +(l.rnaRatio * 100).toFixed(0), l.terminator ? 'yes' : 'no', l.sameOperon ? 'yes' : 'no', l.reason])],
      ['Promoters', ['Gene', '-35 box', 'Spacer (bp)', '-10 box', 'Extended -10 (TG)', 'Score (max 12)', '-10 to start codon (bp)', 'Location', 'At the transcript start seen by RNA-seq'], d.promoters.map((p) => [lab(p.gene), p.seq35, p.spacer, p.seq10, p.extended ? 'yes' : 'no', +p.score.toFixed(1), p.distance, loc(p.record, Math.min(p.box35, p.box10), Math.max(p.box35, p.box10) + 6, p.strand), p.atTranscriptStart ? 'yes' : ''])],
      ['Ribosome binding sites', ['Gene', 'Site', 'Matches to AGGAGG', 'Spacing to start (bp)', 'Start codon', 'Strength', 'Location'], d.rbs.map((r) => [lab(r.gene), r.site, r.score, r.spacing, r.startCodon, r.strength, r.strength === 'none' ? '' : loc(G[r.gene].record, r.start, r.end, G[r.gene].strand)])],
      ['Terminators', ['After gene', 'Location', 'Stem (bp)', 'Loop (nt)', 'ΔG (kcal/mol)', 'T in the tail', 'From gene end (bp)', 'Structure'], d.terminators.map((t) => [lab(t.gene), loc(t.record, t.start, t.end, t.strand), t.stem, t.loopLen, +t.dg.toFixed(1), t.tailT, t.distance, t.structure])],
      ['Read me', ['Note'], [['WARNING: everything in this file was calculated by the program; nobody observed it in an experiment. Some results are false and some real elements are missing.'], ['Calculated by GBX from the sequence' + (d.usedRnaSeq ? ' and from RNA-seq coverage.' : '; no RNA-seq was used.')], ['Transcript ends are read from coverage in steps of 32 bp, up to 600 bp or the next gene: they are approximate. Exact starts need dedicated data (dRNA-seq, Cappable-seq) or 5′ RACE.'], ['Promoters are sigma-70-like matches near genes: many true promoters differ from the consensus, and many matches are not promoters.'], ['Confirm in the lab before drawing conclusions, and call them predictions when you report them.'], ['References for the methods:'], ...refLines('salgado2000', 'moreno2002', 'conway2014', 'hawley1983', 'harley1987', 'shine1974', 'carafa1990', 'kingsford2007', 'sharma2010', 'ettwiller2016').map((x) => [x])]],
    ]);
    if (ok) notify('Excel saved: transcription units, operons, promoters, ribosome binding sites, terminators');
  }
  const operons = $derived((d?.operons ?? []).filter((o) => o.genes.some((i) => has(G[i].label))));
  const inOperon = $derived(new Set((d?.operons ?? []).flatMap((o) => o.genes)));
  const promoters = $derived((d?.promoters ?? []).filter((p) => has(G[p.gene].label)).sort((a, b) => b.score - a.score));
  const rbs = $derived((d?.rbs ?? []).filter((r) => has(G[r.gene].label)));
  const terms = $derived((d?.terminators ?? []).filter((t) => has(G[t.gene].label)).sort((a, b) => a.dg - b.dg));
  const rbsCount = $derived({ strong: (d?.rbs ?? []).filter((r) => r.strength === 'strong').length, weak: (d?.rbs ?? []).filter((r) => r.strength === 'weak').length });

  function base() {
    return (app.genome?.name ?? 'genome').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  }
  async function exportGff() {
    if (!d) return;
    const L: string[] = ['##gff-version 3', '# WARNING: these features were calculated by GBX from the sequence (and RNA-seq coverage); nobody observed them in an experiment.', '# Some are false and some real elements are missing: confirm the ones that matter in the lab and report them as "predicted".', ...refLines('salgado2000', 'hawley1983', 'shine1974', 'carafa1990', 'conway2014').map((x) => `# Method reference: ${x}`)];
    const st = (s: number) => (s > 0 ? '+' : s < 0 ? '-' : '.');
    const esc = (value: string) => encodeURIComponent(value);
    d.operons.forEach((o, i) => L.push(`${esc(rec(o.record))}\tGBX\toperon\t${o.start + 1}\t${o.end}\t.\t${st(o.strand)}\t.\tID=gbx_operon_${i + 1};genes=${o.genes.map((g) => esc(G[g].label)).join(',')};evidence=${o.evidence}`));
    d.units.forEach((u, i) => { if (u.txStart !== null && u.txEnd !== null) L.push(`${esc(rec(u.record))}\tGBX\tprimary_transcript\t${u.txStart + 1}\t${u.txEnd}\t.\t${st(u.strand)}\t.\tID=gbx_tu_${i + 1};genes=${u.genes.map((g) => esc(G[g].label)).join(',')};utr5=${u.utr5};utr3=${u.utr3};evidence=rna-seq_coverage`); });
    d.promoters.forEach((p, i) => {
      const lo = Math.min(p.box35, p.box10), hi = Math.max(p.box35, p.box10) + 6;
      L.push(`${esc(rec(p.record))}\tGBX\tpromoter\t${lo + 1}\t${hi}\t${p.score}\t${st(p.strand)}\t.\tID=gbx_promoter_${i + 1};box35=${p.seq35};box10=${p.seq10};spacer=${p.spacer};gene=${esc(G[p.gene].label)}${p.atTranscriptStart ? ';evidence=rna-seq_transcript_start' : ''}`);
    });
    d.rbs.filter((r) => r.strength !== 'none').forEach((r, i) => L.push(`${esc(rec(G[r.gene].record))}\tGBX\tShine_Dalgarno_sequence\t${r.start + 1}\t${r.end}\t${r.score}\t${st(G[r.gene].strand)}\t.\tID=gbx_rbs_${i + 1};site=${r.site};spacing=${r.spacing};gene=${esc(G[r.gene].label)}`));
    d.terminators.forEach((t, i) => L.push(`${esc(rec(t.record))}\tGBX\tterminator\t${t.start + 1}\t${t.end}\t${t.dg.toFixed(1)}\t${st(t.strand)}\t.\tID=gbx_terminator_${i + 1};dG=${t.dg.toFixed(1)};gene=${esc(G[t.gene].label)}`));
    if (await saveText(`${base()}_predicted_elements.gff3`, L.join('\n') + '\n', 'gff3', 'GFF3')) notify(`Exported ${L.length - 1} predicted elements`);
  }
  async function exportMotif() {
    const m = pred.motif;
    if (!m) return;
    const csv = (value: string | number) => `"${String(value).replaceAll('"', '""')}"`;
    const lines = ['contig,start,end,strand,sequence,mismatches,score_percent,context', ...m.hits.map((h) =>
      [rec(h.record), h.start + 1, h.end, str(h.strand), h.seq, h.mismatches, h.score === undefined ? '' : h.score.toFixed(1), h.context].map(csv).join(','))];
    if (await saveText(`${base()}_motif_${m.pattern}.csv`, lines.join('\n') + '\n', 'csv', 'CSV')) notify(`Exported ${m.hits.length} hits`);
  }

  const SUBS: { id: Sub; label: string; help: string }[] = [
    { id: 'locus', label: 'Locus evidence', help: 'regulatory-evidence' },
    { id: 'units', label: 'Transcription units', help: 'transcription-units' },
    { id: 'operons', label: 'Operons', help: 'operons' },
    { id: 'promoters', label: 'Promoters', help: 'promoters' },
    { id: 'rbs', label: 'Ribosome binding sites', help: 'rbs' },
    { id: 'terminators', label: 'Terminators', help: 'terminators' },
    { id: 'motif', label: 'Motif search', help: 'motif' },
  ];
</script>

<section class="pp" aria-label="Operons and regulation">
  <details class="caveat">
    <summary><b>⚠ Warning: calculated by the program, not observed in the lab. Some results are wrong.</b><u>Read why</u></summary>
    <ul>
      <li><b>How they are obtained.</b> GBX looks in the DNA sequence{d?.usedRnaSeq ? ' and in the RNA-seq coverage' : ''} for the typical features of operons, promoters, ribosome binding sites and terminators.</li>
      <li><b>Why they can be wrong.</b> A typical sequence can occur by chance where there is nothing, and a real element can look unusual: some results are false, and some real elements are missing. The rules come mostly from <i>E. coli</i>.</li>
      <li><b>What to do.</b> Use the list to decide what to check. Confirm the ones that matter with an experiment (reporter fusion, 5′ RACE, dRNA-seq, gel shift, mutant) before you draw conclusions.</li>
      <li><b>How to report them.</b> Write "predicted" or "putative", and cite the method.</li>
    </ul>
    <button class="linkish" onclick={() => openHelp(SUBS.find((x) => x.id === sub)?.help ?? 'operons')}>More in the guide</button> · <button class="linkish" onclick={() => openHelp('references')}>Methods and references</button>
  </details>
  <div class="toolbar">
    <div class="subs" role="tablist">
      {#each SUBS as s (s.id)}
        <button role="tab" aria-selected={sub === s.id} class:on={sub === s.id} onclick={() => (sub = s.id)}>
          {s.label}
          {#if d && s.id === 'operons'}<span>{d.operons.length}</span>{/if}
          {#if d && s.id === 'promoters'}<span>{d.promoters.length}</span>{/if}
          {#if d && s.id === 'rbs'}<span>{rbsCount.strong + rbsCount.weak}</span>{/if}
          {#if d && s.id === 'terminators'}<span>{d.terminators.length}</span>{/if}
        </button>
      {/each}
    </div>
    <span class="sp"></span>
    {#if sub !== 'motif' && sub !== 'locus'}
      <input type="search" placeholder="Filter by gene" bind:value={text} aria-label="Filter by gene" />
      <button onclick={exportGff} disabled={!d} title="All predictions as GFF3, to load in other tools">Export GFF3</button>
      <button onclick={exportXlsx} disabled={!d} title="One Excel file with a sheet for transcription units, operons, promoters, ribosome binding sites and terminators of all genes">Save as Excel…</button>
    {/if}
    <HelpButton id={SUBS.find((s) => s.id === sub)?.help ?? 'operons'} label="How is this predicted?" />
  </div>

  {#if pred.busy}
    <p class="none" role="status">Scanning the genome for candidate elements…</p>
  {:else if pred.error}
    <p class="none" role="status">Candidate scan failed: {pred.error} <button onclick={() => runPredictions()}>Retry</button></p>
  {/if}
  {#if sub === 'locus'}
    <div class="body"><RegulationLocus /></div>
  {:else if d || sub === 'motif'}
    <div class="body">
      {#if sub === 'units' && d}
        <p class="summary">
          <strong>{num(d.units.length)}</strong> transcription units: {num(d.operons.length)} with several genes (operons) and {num(d.units.length - d.operons.length)} with one gene.
          {#if d.usedRnaSeq}For <strong>{num(withEnds)}</strong> the RNA-seq coverage is deep enough to read where the transcript begins and ends (5′ and 3′ UTR). The ends are approximate (steps of 32 bp, search up to 600 bp or the next gene; "≥" means the coverage went on to that limit). Exact starts need dRNA-seq, Cappable-seq or 5′ RACE.{:else}Add RNA-seq samples to estimate where each transcript begins and ends.{/if}
        </p>
        <table>
          <thead><tr><th class="l">Genes</th><th class="l">Location of the genes</th><th title="From the start of the transcript to the first start codon">5′ UTR</th><th title="From the last stop codon to the end of the transcript">3′ UTR</th><th title="Mean coverage of the genes per million fragments">Coverage</th></tr></thead>
          <tbody>
            {#each units.slice(0, 400) as u, i (i)}
              <tr onclick={() => go(u.record, u.txStart ?? u.start, u.txEnd ?? u.end)}>
                <td class="l">{#if u.genes.length > 1}<b>{u.genes.length} genes:</b> {/if}{u.genes.map((g) => G[g].label).join(' → ')}</td>
                <td class="l mono">{rec(u.record)}:{num(u.start + 1)}–{num(u.end)} ({str(u.strand)})</td>
                <td>{utr(u.utr5, u.open5)}</td>
                <td>{utr(u.utr3, u.open3)}</td>
                <td>{u.depth === null ? '—' : dec(u.depth, u.depth < 10 ? 2 : 0)}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if units.length > 400}<p class="summary">The first 400 of {num(units.length)} units are shown: filter by gene, or save the Excel file to have all of them.</p>{/if}
      {:else if sub === 'operons' && d}
        <p class="summary">
          <strong>{num(d.operons.length)}</strong> predicted operons with {num(d.operons.reduce((a, o) => a + o.genes.length, 0))} genes; {num(G.length - inOperon.size)} genes fall outside the predicted operons.
          {#if d.usedRnaSeq}Evidence: intergenic distance and RNA-seq coverage across each gap (mean of {rna.samples.filter((s) => s.status === 'done').length} samples).{:else}Based on intergenic distance only: stranded RNA-seq coverage can support or challenge candidate boundaries.{/if}
        </p>
        <table>
          <thead><tr><th class="l">Genes</th><th>Size</th><th class="l">Location</th><th class="l">Evidence</th></tr></thead>
          <tbody>
            {#each operons as o, i (i)}
              <tr onclick={() => go(o.record, o.start, o.end)}>
                <td class="l"><b>{o.genes.length} genes:</b> {o.genes.map((g) => G[g].label).join(' → ')}</td>
                <td>{num(o.end - o.start)} bp</td>
                <td class="l mono">{rec(o.record)}:{num(o.start + 1)}–{num(o.end)} ({str(o.strand)})</td>
                <td class="l"><span class="chip" class:rna={o.evidence === 'rna-seq'}>{o.evidence === 'rna-seq' ? 'RNA-seq' : 'distance'}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
        <h4>Every pair of neighbouring genes on the same strand</h4>
        <table>
          <thead><tr><th class="l">Genes</th><th title="Bases between the two genes (negative = overlap)">Gap</th>{#if d.usedRnaSeq}<th title="Mean coverage in the gap as % of the weaker gene">RNA in gap</th>{/if}<th class="l">Same operon?</th><th class="l">Why</th></tr></thead>
          <tbody>
            {#each d.links.filter((l) => has(G[l.left].label) || has(G[l.right].label)) as l, i (i)}
              <tr onclick={() => go(G[l.left].record, Math.min(G[l.left].start, G[l.right].start), Math.max(G[l.left].end, G[l.right].end))}>
                <td class="l">{G[l.left].label} → {G[l.right].label}</td>
                <td>{num(l.distance)} bp</td>
                {#if d.usedRnaSeq}<td>{l.rnaRatio === null ? '—' : `${dec(l.rnaRatio * 100, 0)}%`}</td>{/if}
                <td class="l"><span class:yes={l.sameOperon} class:no={!l.sameOperon}>{l.sameOperon ? 'yes' : 'no'}</span></td>
                <td class="l dim">{l.reason}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if sub === 'promoters' && d}
        <p class="summary">
          <strong>{num(d.promoters.length)}</strong> candidate σ70 promoters upstream of genes, matching the −35 box (TTGACA) and the −10 box (TATAAT, Pribnow box) with a 15–19 bp spacer. Score: matches out of 12, minus 0.5 per base of spacer away from 17, plus 1 for an extended −10 (TG). Many real promoters score lower and many high scores are chance matches: treat these as sequence candidates and check against independently mapped TSS when available.
        </p>
        <table>
          <thead><tr><th class="l">Gene</th><th class="l">−35</th><th>Spacer</th><th class="l">−10</th><th>Score</th><th title="Bases from the end of the −10 box to the start codon">To start</th><th class="l">Location</th></tr></thead>
          <tbody>
            {#each promoters as p, i (i)}
              <tr onclick={() => goRegion(p.record, Math.min(p.box35, p.box10), Math.max(p.box35, p.box10) + 6, { kind: 'regulatory', strand: p.strand, regClass: 'promoter' })}>
                <td class="l"><b>{G[p.gene].label}</b>{#if p.atTranscriptStart} <span class="chip rna" title="This promoter lies where the RNA-seq coverage of the transcript begins">at RNA-seq start</span>{/if}</td>
                <td class="l mono">{p.seq35}</td>
                <td>{p.spacer}</td>
                <td class="l mono">{p.extended ? 'tg' : ''}{p.seq10}</td>
                <td>{dec(p.score, 1)}</td>
                <td>{num(p.distance)} bp</td>
                <td class="l mono">{rec(p.record)}:{num(Math.min(p.box35, p.box10) + 1)} ({str(p.strand)})</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if sub === 'rbs' && d}
        <p class="summary">
          Shine–Dalgarno sequence (consensus <span class="mono">AGGAGG</span>, complementary to the 3′ end of 16S rRNA) searched 4–21 bases upstream of each CDS start: <strong>{rbsCount.strong}</strong> strong (≥ 5 of 6 bases), <strong>{rbsCount.weak}</strong> weak (4 of 6), {num((d.rbs ?? []).length - rbsCount.strong - rbsCount.weak)} without a recognisable site. The optimal spacing to the start codon is about 5–9 bases. The absence of a match means no canonical site was detected by this rule. Leaderless translation requires separate evidence.
        </p>
        <table>
          <thead><tr><th class="l">Gene</th><th class="l">Site</th><th>Matches</th><th title="Bases between the site and the start codon">Spacing</th><th class="l">Start codon</th><th class="l">Strength</th></tr></thead>
          <tbody>
            {#each rbs as r, i (i)}
              {@const gn = G[r.gene]}
              <tr onclick={() => (r.strength !== 'none' ? goRegion(gn.record, r.start, r.end, { kind: 'regulatory', strand: gn.strand, regClass: 'ribosome_binding_site' }) : go(gn.record, gn.start, gn.end, gn))}>
                <td class="l"><b>{gn.label}</b></td>
                <td class="l mono">{r.site || '—'}</td>
                <td>{r.score}/6</td>
                <td>{r.strength === 'none' ? '' : r.spacing}</td>
                <td class="l mono">{r.startCodon}</td>
                <td class="l"><span class="chip s-{r.strength}">{r.strength}</span></td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if sub === 'terminators' && d}
        <p class="summary">
          <strong>{num(d.terminators.length)}</strong> candidate rho-independent terminators just after genes: a GC-rich hairpin (stem 4–16 bp, loop 3–8) followed by a tract of at least 4 U in 8 bases. ΔG is a simple estimate (more negative = more stable hairpin); in the structure, stem bases are uppercase. Rho-dependent terminators have no clear sequence signal and are not predicted.
        </p>
        <table>
          <thead><tr><th class="l">After gene</th><th title="Estimated hairpin free energy, kcal/mol">ΔG</th><th>Stem</th><th>Loop</th><th>U-tract</th><th title="From the gene end">Distance</th><th class="l">Structure (stem uppercase)</th></tr></thead>
          <tbody>
            {#each terms as t, i (i)}
              <tr onclick={() => goRegion(t.record, t.start, t.end, { kind: 'regulatory', strand: t.strand, regClass: 'terminator' })}>
                <td class="l"><b>{G[t.gene].label}</b></td>
                <td>{dec(t.dg, 1)}</td>
                <td>{t.stem}</td>
                <td>{t.loopLen}</td>
                <td>{t.tailT}/8</td>
                <td>{num(t.distance)} bp</td>
                <td class="l mono">{t.structure}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else if sub === 'motif'}
        <div class="motif">
          <label>Motif <input class="mono" bind:value={pattern} placeholder="e.g. TTGACA or TGTNNNNNNACA" onkeydown={(e) => e.key === 'Enter' && runMotif(pattern, mism)} /></label>
          <label>Mismatches <select bind:value={mism}>{#each [0, 1, 2, 3] as v (v)}<option value={v}>{v}</option>{/each}</select></label>
          <button class="primary" onclick={() => runMotif(pattern, mism)} disabled={pred.motifBusy}>{pred.motifBusy ? 'Searching…' : 'Search both strands'}</button>
          <button onclick={exportMotif} disabled={!pred.motif?.hits.length}>Export CSV</button>
          <span class="dim">IUPAC: R = A/G, Y = C/T, W = A/T, S = C/G, K = G/T, M = A/C, N = any</span>
        </div>
        <details class="known">
          <summary>Or search with known sites of a regulator (matrix)</summary>
          <p class="summary">Paste the known binding sites, one per line, all of the same length (aligned). GBX builds a matrix that knows which positions vary, then scores every position of the genome on both strands: more sensitive than one consensus with mismatches.</p>
          <div class="motif">
            <textarea class="mono" rows="5" bind:value={sitesText} placeholder={'TGTGATCTAGATCACA\nTGTGAGTTAGCTCACT\nTGTGACGCCGTGCAAA'} aria-label="Known sites, one per line"></textarea>
            <label title="Share of the best possible score that a site must reach: higher = fewer, better hits">Score at least <select bind:value={minScore}>{#each [60, 70, 80, 90] as v (v)}<option value={v}>{v}%</option>{/each}</select></label>
            <button class="primary" onclick={() => runMatrix(siteList, minScore)} disabled={pred.motifBusy || siteList.length < 2}>{pred.motifBusy ? 'Searching…' : `Search with ${siteList.length} sites`}</button>
          </div>
        </details>
        {#if pred.motif}
          <p class="summary">
            <strong>{num(pred.motif.total)}</strong> matches of <span class="mono">{pred.motif.pattern}</span> {#if pred.motif.matrix}(consensus of your {pred.motif.matrix.sites} sites; lower case = variable position) scoring at least {pred.motif.matrix.minScore}% of the best possible, best first,{:else}with up to {pred.motif.mismatches} mismatches{/if} on both strands{pred.motif.total > pred.motif.hits.length ? ` (first ${num(pred.motif.hits.length)} shown)` : ''}.
            Match frequency depends on base composition, degeneracy and allowed mismatches. The context column describes position, while binding and regulatory effect require separate evidence.
          </p>
          <table>
            <thead><tr><th class="l">Location</th><th class="l">Strand</th><th class="l">Sequence</th>{#if pred.motif.matrix}<th>Score</th>{/if}<th title="Differences from the consensus">Mismatches</th><th class="l">Context</th></tr></thead>
            <tbody>
              {#each pred.motif.hits as h, i (i)}
                <tr onclick={() => goRegion(h.record, h.start, h.end)}>
                  <td class="l mono">{rec(h.record)}:{num(h.start + 1)}–{num(h.end)}</td>
                  <td class="l">{str(h.strand)}</td>
                  <td class="l mono">{h.seq}</td>
                  {#if pred.motif.matrix}<td>{h.score === undefined ? '' : `${dec(h.score, 0)}%`}</td>{/if}
                  <td>{h.mismatches}</td>
                  <td class="l" class:up={h.context.includes('upstream')}>{h.context}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        {/if}
      {/if}
    </div>
  {/if}
</section>

<style>
  .pp {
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
  .subs {
    display: flex;
    gap: 4px;
    flex-wrap: wrap;
  }
  .subs button {
    height: 26px;
    padding: 0 10px;
    font-size: 12.5px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .subs button.on {
    background: var(--selected-bg);
    font-weight: 700;
    border-color: var(--accent);
  }
  .subs span {
    color: var(--ink-muted);
    font-weight: 400;
    font-size: 11.5px;
  }
  .sp {
    flex: 1;
  }
  .toolbar input {
    width: 160px;
  }
  .body {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-bottom: 12px;
  }
  .summary {
    margin: 0;
    padding: 8px 14px;
    font-size: 12.5px;
    line-height: 1.5;
    max-width: 130ch;
  }
  h4 {
    margin: 14px 14px 4px;
    font-size: 12.5px;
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
  td.l {
    white-space: normal;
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
  .dim {
    color: var(--ink-muted);
  }
  .chip {
    display: inline-block;
    padding: 1px 7px;
    border-radius: 10px;
    font-size: 11.5px;
    font-weight: 600;
    border: 1px solid var(--line);
    color: var(--ink-muted);
  }
  .chip.rna,
  .chip.s-strong {
    color: #2e9d5b;
    border-color: #2e9d5b;
  }
  .chip.s-weak {
    color: #b26b00;
    border-color: #b26b00;
  }
  .yes {
    color: #2e9d5b;
    font-weight: 700;
  }
  .no {
    color: var(--ink-muted);
  }
  td.up {
    color: #2e9d5b;
    font-weight: 600;
  }
  .motif {
    display: flex;
    gap: 10px;
    align-items: center;
    flex-wrap: wrap;
    padding: 8px 14px;
    font-size: 12.5px;
  }
  .motif label {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .motif input {
    width: 220px;
  }
  .none {
    padding: 18px;
    color: var(--ink-muted);
  }
  .known { margin: 6px 0; font-size: 12.5px; }
  .known summary { cursor: pointer; color: var(--accent); }
  .known textarea { width: 260px; resize: vertical; }
  .caveat { margin: 0; padding: 4px 10px; font-size: 12px; line-height: 1.4; background: color-mix(in srgb, #d98a00 13%, transparent); border-bottom: 1px solid color-mix(in srgb, #d98a00 38%, transparent); }
  .caveat summary { cursor: pointer; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .caveat[open] summary { white-space: normal; }
  .caveat summary u { color: var(--accent); margin-left: 4px; }
  .caveat ul { margin: 4px 0 2px; padding-left: 18px; }
  .caveat[open] { max-height: 45%; overflow: auto; }
  .linkish { background: none; border: 0; padding: 0; min-height: 0; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; }
</style>
