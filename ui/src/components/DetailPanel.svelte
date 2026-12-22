<script lang="ts">
  import { app, focusFeature, notify, selectFeature, stepFeature } from '../lib/store.svelte';
  import RegionPanel from './RegionPanel.svelte';
  import ExpressionChart from './ExpressionChart.svelte';
  import PrimerPanel from './PrimerPanel.svelte';
  import OnlineSearch from './OnlineSearch.svelte';
  import { exportGeneReport } from '../lib/report.svelte';
  let reporting = $state(false);
  async function geneSheet() {
    if (!d) return;
    reporting = true;
    try { await exportGeneReport(d); } finally { reporting = false; }
  }
  import { copyText } from '../lib/api';
  import { kindStyle } from '../lib/colors';
  import { num, strandSymbol, wrap } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  import FeatureEditor from './FeatureEditor.svelte';
  let { onregulation, onnote }: { onregulation?: () => void; onnote?: () => void } = $props();
  let editing = $state(false);
  let editingId = -1;
  $effect(() => {
    if (d && d.feature.id !== editingId) {
      editing = false;
      editingId = d.feature.id;
    }
  });

  const d = $derived(app.detail);
  const quals = $derived((d?.qualifiers ?? []).filter(([k]) => k !== 'translation'));
  const product = $derived(d?.qualifiers.find(([k]) => k === 'product')?.[1] ?? '');
  const locusTag = $derived(d?.qualifiers.find(([k]) => k === 'locus_tag')?.[1] ?? '');
  // open/closed state of the long sections, remembered on this computer
  const FOLD_KEY = 'gbx.detailFolds';
  function loadFolds(): Record<string, boolean> {
    try { return { quals: true, protein: false, dna: false, ...JSON.parse(localStorage.getItem(FOLD_KEY) ?? '{}') }; } catch { return { quals: true, protein: false, dna: false }; }
  }
  let folds = $state(loadFolds());
  function fold(k: string) {
    folds[k] = !folds[k];
    try { localStorage.setItem(FOLD_KEY, JSON.stringify(folds)); } catch { /* storage unavailable */ }
  }

  async function copy(text: string, what: string) {
    try {
      await copyText(text);
      notify(`${what} copied to the clipboard`);
    } catch {
      notify('Cannot access the clipboard', 'error');
    }
  }

  function fastaHeader(): string {
    if (!d) return '';
    const f = d.feature;
    const id = d.qualifiers.find(([k]) => k === 'locus_tag')?.[1] ?? f.name;
    return `>${id} ${f.name !== id ? f.name + ' ' : ''}${product ? product + ' ' : ''}[${d.recordName}:${f.start + 1}-${f.end}(${strandSymbol(f.strand)})]`;
  }

  function isLink(k: string, v: string) {
    return k === 'db_xref' || k === 'Dbxref' ? v : '';
  }
</script>

<aside class="detail" aria-label="Feature details">
  {#if d}
    {@const f = d.feature}
    <header>
      <div class="kindline">
        <span class="sw" style:background={kindStyle(f.kind).fill}></span>
        <span>{kindStyle(f.kind).label}</span>
        {#if f.pseudo}<span class="tag">pseudogene</span>{/if}
        {#if f.partial5 || f.partial3}<span class="tag" title="The feature continues beyond the annotated ends (partial)">partial</span>{/if}
        <button class="close" onclick={() => selectFeature(null)} aria-label="Close details">×</button>
      </div>
      <h2>{f.name}</h2>
      {#if locusTag && locusTag !== f.name}<p class="ltag">{locusTag}</p>{/if}
      {#if product && product !== f.name}<p class="product">{product}</p>{/if}
    </header>

    <dl class="facts">
      <dt>Position</dt>
      <dd>{d.recordName}:{num(f.start + 1)}–{num(f.end)}</dd>
      <dt>Strand</dt>
      <dd>{f.strand > 0 ? 'forward (+), read left to right' : f.strand < 0 ? 'reverse (−), read right to left' : 'not specified'}</dd>
      <dt>Length</dt>
      <dd>{num(d.length)} nt{#if d.protein}{' · '}{num(d.protein.length)} aa{/if}</dd>
      <dt>Location</dt>
      <dd class="mono loc">{d.location}</dd>
    </dl>

    {#if d.translationDiffers}
      <p class="warn">The annotated translation differs from the one computed from the sequence (genetic code {d.translTable}).</p>
    {/if}
    {#if d.hasRemote}
      <p class="warn">Part of the location refers to another sequence and is not shown.</p>
    {/if}

    <div class="step" role="group" aria-label="Neighbouring features">
      <button onclick={() => stepFeature(-1)} title="Previous feature ([)">‹ Previous</button>
      <button onclick={() => stepFeature(1)} title="Next feature (])">Next ›</button>
    </div>

    <div class="actions">
      <button onclick={() => focusFeature(f)}>Centre</button>
      {#if onregulation}<button onclick={onregulation}>Regulation</button>{/if}
      {#if onnote}<button onclick={onnote}>Note at locus</button>{/if}
      <button onclick={() => (editing = !editing)} class:on={editing} title="Change type, position or qualifiers, or delete this feature">Edit</button>
      <button onclick={geneSheet} disabled={reporting} title="One document with position, neighbours, expression, primers, domains and sequences">{reporting ? 'Writing…' : 'PDF sheet'}</button>
      {#if d.nucleotides}
        <button onclick={() => copy(`${fastaHeader()}\n${wrap(d.nucleotides)}\n`, 'DNA sequence (FASTA)')}>Copy DNA</button>
      {/if}
      {#if d.protein}
        <button onclick={() => copy(`${fastaHeader()}\n${wrap(d.protein)}\n`, 'Protein sequence (FASTA)')}>Copy protein</button>
      {/if}
    </div>

    {#if editing}
      <FeatureEditor mode="edit" featureId={f.id} record={f.record} start={f.start} end={f.end} strand={f.strand || 1} kind={f.kind} qualifiers={d.qualifiers} onclose={() => (editing = false)} />
    {/if}

    <ExpressionChart featureId={f.id} />

    <OnlineSearch {d} />

    {#if app.genome?.records[f.record]?.hasSequence}
      <PrimerPanel featureId={f.id} label={d.qualifiers.find(([k]) => k === 'locus_tag')?.[1] ?? f.name} />
    {/if}

    <section>
      <h3><button class="disclose" onclick={() => fold('quals')} aria-expanded={folds.quals}>{folds.quals ? '▾' : '▸'} Qualifiers <span class="src">{quals.length}</span></button> <HelpButton id="features" /></h3>
      {#if folds.quals}
      <dl class="quals">
        {#each quals as [k, v], i (i)}
          <dt>{k}</dt>
          <dd>
            {#if v === ''}<span class="flag">yes</span>{:else if isLink(k, v)}<span class="mono">{v}</span>{:else}{v}{/if}
          </dd>
        {/each}
      </dl>
      {/if}
    </section>

    {#if d.protein}
      <section>
        <h3>
          <button class="disclose" onclick={() => fold('protein')} aria-expanded={folds.protein}>{folds.protein ? '▾' : '▸'} Protein</button>
          <span class="src">{d.protein.replace(/\*$/, '').length} aa · {d.proteinSource === 'annotation' ? 'from the annotation' : `computed, genetic code ${d.translTable}`}</span>
        </h3>
        {#if folds.protein}<pre class="seq">{d.protein}</pre>{/if}
      </section>
    {/if}

    {#if d.nucleotides}
      <section>
        <h3>
          <button class="disclose" onclick={() => fold('dna')} aria-expanded={folds.dna}>
            {folds.dna ? '▾' : '▸'} DNA sequence
          </button>
        </h3>
        {#if folds.dna}
          <pre class="seq">{d.nucleotides}{d.nucleotidesTruncated ? ' …' : ''}</pre>
        {/if}
      </section>
    {/if}
  {:else if app.selected !== null}
    <p role="status">Loading feature details…</p>
  {:else if app.region}
    {#if onnote}<div class="actions"><button onclick={onnote}>Note at selection</button></div>{/if}
    <RegionPanel />
  {/if}
</aside>

<style>
  .detail {
    height: 100%;
    overflow-y: auto;
    background: var(--panel);
    border-left: 1px solid var(--line);
    padding: 14px 16px 24px;
  }
  header {
    margin-bottom: 12px;
  }
  .kindline {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    color: var(--ink-muted);
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 2px;
  }
  .tag {
    font-size: 11.5px;
    padding: 0 6px;
    border-radius: 9px;
    border: 1px solid var(--line);
  }
  .close {
    margin-left: auto;
    border: none;
    background: none;
    font-size: 20px;
    line-height: 1;
    color: var(--ink-muted);
    padding: 0 4px;
    border-radius: 4px;
  }
  .close:hover {
    background: var(--hover);
    color: var(--ink);
  }
  h2 {
    margin: 6px 0 2px;
    font-size: 21px;
    line-height: 1.2;
    font-weight: 700;
    word-break: break-word;
  }
  .ltag {
    margin: 0 0 2px;
    font-family: var(--mono);
    font-size: 13px;
    color: var(--ink-muted);
  }
  .product {
    margin: 0;
    font-size: 14px;
    line-height: 1.4;
  }
  .facts,
  .quals {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 5px 12px;
    margin: 0;
    font-size: 12.5px;
  }
  dt {
    color: var(--ink-muted);
  }
  dd {
    margin: 0;
    word-break: break-word;
    font-variant-numeric: tabular-nums;
  }
  .mono {
    font-family: var(--mono);
    font-size: 12px;
  }
  .loc {
    word-break: break-all;
  }
  .warn {
    margin: 12px 0 0;
    padding: 8px 10px;
    font-size: 12.5px;
    border-radius: 6px;
    background: var(--warn-bg);
    color: var(--warn-ink);
  }
  .step {
    display: flex;
    gap: 6px;
    margin: 14px 0 0;
  }
  .step button {
    flex: 1;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 14px 0 6px;
  }
  section {
    margin-top: 16px;
  }
  h3 {
    font-size: 13px;
    margin: 0 0 8px;
    font-weight: 700;
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .src {
    font-weight: 400;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .flag {
    color: var(--ink-muted);
  }
  .seq {
    margin: 0;
    font-family: var(--mono);
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-all;
    padding: 8px 10px;
    background: var(--track-bg);
    border: 1px solid var(--line);
    border-radius: 6px;
    user-select: text;
  }
  .disclose {
    border: none;
    background: none;
    padding: 0;
    font: inherit;
    font-weight: 700;
    color: inherit;
  }

</style>
