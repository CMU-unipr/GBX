<script lang="ts">
  import { layoutRect, viewport } from '../lib/ui-scale.svelte';
  // A short guided tour of the main areas, shown once after the first genome
  // is opened and available any time from the Guide and the analysis finder.
  import { tick } from 'svelte';

  let { onclose }: { onclose: () => void } = $props();

  type Step = { sel: string; title: string; text: string };
  const ALL: Step[] = [
    { sel: '[data-tour="search"]', title: 'Find anything', text: 'Type a gene name, a locus tag, a word of the product (e.g. "kinase") or coordinates such as contig:1000-5000, then Enter.' },
    { sel: '[data-tour="view"]', title: 'The genome view', text: 'Drag to move, use the mouse wheel or + and − to zoom, click a gene to see its details. Shift+drag selects a region (for primers, notes or to add a feature). The RNA-seq coverage of your BAM files is drawn under the genes.' },
    { sel: '[data-tour="tracks"]', title: 'What the view shows', text: 'Choose the tracks: GC plots, reading frames, each RNA-seq sample or one track per condition, your BED/bedGraph/VCF files. Colours explains the feature colours and hides types you do not need.' },
    { sel: '[data-tour="rail"]', title: 'Contigs and samples', text: 'Switch between contigs, add BAM files, rename samples and set their condition (the groups compared by differential expression).' },
    { sel: '[data-tour="groups"]', title: 'Four groups of panels', text: 'Genes, RNA-seq, Sequence, Compare & notes: pick a group here and its panels appear next to it, so the bar stays short.' },
    { sel: '[data-tour="tables"]', title: 'Tables and analyses', text: 'Features, expression values, differential expression, QC, operons and promoters, codon usage, variants, notes… Each tab has a ? that explains what it does and how to read it.' },
    { sel: '[data-tour="panels"]', title: 'Make space', text: 'Show or hide the panels, or pick a quick layout: Genome first, Balanced or Tables first. Focus keeps only the genome.' },
    { sel: '[data-tour="export"]', title: 'Take your results out', text: 'All genes or all proteins as FASTA, the gene table for Excel, GenBank, GFF3 and a PDF report of the genome. Each analysis also has its own Excel and PDF buttons.' },
    { sel: '[data-tour="analysis"]', title: 'Find a function', text: 'Ctrl+K (⌘K on Mac) opens a search over every analysis and export: type what you want to do, in English or Italian. For example "databases" to download Swiss-Prot and compare your genes with it.' },
    { sel: '[data-tour="guide"]', title: 'Every function explained', text: 'The Guide (F1) explains each analysis for non-specialists: what it does, how to read the results, how reliable they are and the common pitfalls. You can restart this tour from there.' },
  ];

  const steps = ALL.filter((s) => document.querySelector(s.sel));
  let i = $state(0);
  let rect = $state<DOMRect | null>(null);
  const step = $derived(steps[i]);

  async function measure() {
    await tick();
    const el = step ? (document.querySelector(step.sel) as HTMLElement | null) : null;
    rect = el ? layoutRect(el) : null;
  }
  $effect(() => {
    void i;
    void measure();
  });
  function next() {
    if (i < steps.length - 1) i++;
    else onclose();
  }
  // ignore the key press that opened the tour (e.g. Enter in the analysis finder)
  const openedAt = performance.now();
  function onkey(e: KeyboardEvent) {
    if (performance.now() - openedAt < 400) return;
    if (e.key === 'Escape') { e.preventDefault(); onclose(); }
    else if (e.key === 'ArrowRight' || e.key === 'Enter') { e.preventDefault(); next(); }
    else if (e.key === 'ArrowLeft' && i > 0) { e.preventDefault(); i--; }
  }
  // bubble below the target when there is room, otherwise above, otherwise inside
  const bubble = $derived.by(() => {
    if (!rect) return { left: 24, top: 24 };
    const w = 340, h = 190, pad = 12;
    const left = Math.max(12, Math.min(rect.left + rect.width / 2 - w / 2, viewport().w - w - 12));
    if (rect.bottom + pad + h < viewport().h) return { left, top: rect.bottom + pad };
    if (rect.top - pad - h > 0) return { left, top: rect.top - pad - h };
    return { left, top: Math.max(12, rect.top + 16) };
  });
</script>

<svelte:window onkeydown={onkey} onresize={() => void measure()} />

{#if step}
  <div class="veil" role="presentation" onclick={onclose}></div>
  {#if rect}
    <div class="spot" style:left="{rect.left - 4}px" style:top="{rect.top - 4}px" style:width="{rect.width + 8}px" style:height="{rect.height + 8}px"></div>
  {/if}
  <div class="bubble" role="dialog" aria-modal="true" aria-labelledby="gbx-tour-title" style:left="{bubble.left}px" style:top="{bubble.top}px">
    <p class="count">{i + 1} / {steps.length}</p>
    <h3 id="gbx-tour-title">{step.title}</h3>
    <p>{step.text}</p>
    <div class="btns">
      <button onclick={onclose}>Skip tour</button>
      <span></span>
      {#if i > 0}<button onclick={() => i--}>Back</button>{/if}
      <button class="primary" onclick={next}>{i < steps.length - 1 ? 'Next' : 'Start working'}</button>
    </div>
  </div>
{/if}

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 90;
  }
  .spot {
    position: fixed;
    z-index: 91;
    border-radius: 10px;
    box-shadow: 0 0 0 9999px rgb(10 8 20 / 0.55);
    outline: 2px solid var(--accent);
    pointer-events: none;
    transition: all 0.25s ease;
  }
  @media (prefers-reduced-motion: reduce) {
    .spot {
      transition: none;
    }
  }
  .bubble {
    position: fixed;
    z-index: 92;
    width: 340px;
    padding: 14px 16px 12px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 16px 40px rgb(0 0 0 / 0.3);
    font-size: 13.5px;
    line-height: 1.5;
  }
  h3 {
    margin: 0 0 6px;
    font-size: 15px;
  }
  p {
    margin: 0 0 10px;
  }
  .count {
    margin: 0 0 2px;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .btns {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .btns span {
    flex: 1;
  }
</style>
