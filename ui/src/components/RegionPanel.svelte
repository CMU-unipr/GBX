<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import PrimerPanel from './PrimerPanel.svelte';
  import FeatureEditor from './FeatureEditor.svelte';
  let adding = $state(false);
  let addKey = '';
  $effect(() => {
    const k = app.region ? `${app.region.record}:${app.region.start}:${app.region.end}` : '';
    if (k !== addKey) {
      adding = false;
      addKey = k;
    }
  });
  import { app, notify, setView, recordPlace } from '../lib/store.svelte';
  import { call, copyText } from '../lib/api';
  import { codeById, codonAA, complement } from '../lib/seq';
  import { num, wrap } from '../lib/format';

  const MAX = 2_000_000;
  let seq = $state('');
  let loadedKey = '';
  let frame = $state(1); // 1..3 forward, -1..-3 reverse

  const r = $derived(app.region);
  const recName = $derived(r ? app.genome?.records[r.record]?.name ?? '' : '');
  const hasSeq = $derived(r ? app.genome?.records[r.record]?.hasSequence ?? false : false);

  $effect(() => {
    const g = app.genome;
    if (!g || !r || !hasSeq) return;
    const key = `${g.id}:${r.record}:${r.start}:${r.end}`;
    if (key === loadedKey) return;
    loadedKey = key;
    seq = '';
    if (r.end - r.start > MAX) return;
    call<{ seq: string }>('get_sequence', { genomeId: g.id, record: r.record, start: r.start, end: r.end }).then((x) => {
      if (loadedKey === key) seq = x.seq;
    });
  });

  const gc = $derived.by(() => {
    if (!seq) return null;
    let g = 0, c = 0, at = 0;
    for (const b of seq) {
      if (b === 'G') g++;
      else if (b === 'C') c++;
      else if (b === 'A' || b === 'T') at++;
    }
    return g + c + at ? ((g + c) / (g + c + at)) * 100 : null;
  });

  function revcomp(s: string) {
    let out = '';
    for (let i = s.length - 1; i >= 0; i--) out += complement(s[i]);
    return out;
  }

  const translation = $derived.by(() => {
    if (!seq) return '';
    const code = codeById(app.settings.geneticCode);
    const src = frame > 0 ? seq : revcomp(seq);
    const off = Math.abs(frame) - 1;
    let out = '';
    for (let i = off; i + 3 <= src.length && out.length < 200_000; i += 3) out += codonAA(src[i], src[i + 1], src[i + 2], code);
    return out;
  });

  const header = $derived(r ? `${recName}:${r.start + 1}-${r.end}` : '');

  async function copy(text: string, what: string) {
    try {
      await copyText(text);
      notify(`${what} copied to the clipboard`);
    } catch {
      notify('Cannot access the clipboard', 'error');
    }
  }
</script>

{#if r}
  <header>
    <div class="kindline">
      <span>Selected region</span> <HelpButton id="region" />
      <button class="close" onclick={() => (app.region = null)} aria-label="Clear the selection">×</button>
    </div>
    <h2>{num(r.end - r.start)} bp</h2>
    <p class="where">{recName}:{num(r.start + 1)}–{num(r.end)}</p>
  </header>

  <dl class="facts">
    <dt>GC content</dt>
    <dd>{gc === null ? '—' : `${gc.toLocaleString('en-US', { maximumFractionDigits: 1 })}%`}</dd>
  </dl>

  {#if !hasSeq}
    <p class="note">This sequence has no bases in the file.</p>
  {:else if r.end - r.start > MAX}
    <p class="note">The region is too large to copy (over {num(MAX)} bp).</p>
  {:else}
    <div class="actions">
      <button onclick={() => { setView(r.start, r.end); recordPlace(); }}>Zoom to the region</button>
      <button onclick={() => (adding = !adding)} title="Annotate this region as a new feature (gene, ncRNA, promoter…)">Add feature here</button>
      <button onclick={() => copy(`>${header}\n${wrap(seq)}\n`, 'Sequence (FASTA)')} disabled={!seq}>Copy sequence</button>
      <button onclick={() => copy(`>${header} reverse complement\n${wrap(revcomp(seq))}\n`, 'Reverse complement')} disabled={!seq}>Copy reverse complement</button>
    </div>

    {#if adding}
      <FeatureEditor mode="add" record={r.record} start={r.start} end={r.end} kind={r.kind ?? 'misc_feature'} strand={r.strand ?? 1} regClass={r.regClass ?? ''} onclose={() => (adding = false)} />
    {/if}
    <section>
      <h3>Translation <HelpButton id="reading-frames" /></h3>
      <div class="frames" role="group" aria-label="Reading frame">
        {#each [1, 2, 3, -1, -2, -3] as f (f)}
          <button class:on={frame === f} onclick={() => (frame = f)}>{f > 0 ? `+${f}` : `−${-f}`}</button>
        {/each}
      </div>
      <pre class="seq">{translation}</pre>
      <button class="copy-aa" onclick={() => copy(`>${header} frame ${frame > 0 ? '+' : '−'}${Math.abs(frame)}\n${wrap(translation)}\n`, 'Translation')} disabled={!translation}>Copy translation</button>
    </section>
  {/if}
  {#if hasSeq && r.end - r.start >= 80 && r.end - r.start <= 20000}
    <PrimerPanel region={r} label={`${recName}_${r.start + 1}`} />
  {/if}
  <p class="hint">Tip: hold Shift and drag in the view to select another region.</p>
{/if}

<style>
  header {
    margin-bottom: 12px;
  }
  .kindline {
    display: flex;
    align-items: center;
    font-size: 12.5px;
    color: var(--ink-muted);
  }
  .close {
    margin-left: auto;
    border: none;
    background: none;
    font-size: 20px;
    line-height: 1;
    color: var(--ink-muted);
    padding: 0 4px;
    height: auto;
  }
  h2 {
    margin: 6px 0 2px;
    font-size: 21px;
    font-weight: 700;
  }
  .where {
    margin: 0;
    font-size: 13px;
    font-variant-numeric: tabular-nums;
  }
  .facts {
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
  }
  .frames {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 7px;
    overflow: hidden;
    margin-bottom: 8px;
  }
  .frames button {
    flex: 1;
    border: none;
    border-radius: 0;
    background: none;
    font-variant-numeric: tabular-nums;
  }
  .frames button.on {
    background: var(--selected-bg);
    font-weight: 700;
  }
  .seq {
    margin: 0 0 8px;
    font-family: var(--mono);
    font-size: 12px;
    line-height: 1.5;
    white-space: pre-wrap;
    word-break: break-all;
    max-height: 260px;
    overflow-y: auto;
    padding: 8px 10px;
    background: var(--track-bg);
    border: 1px solid var(--line);
    border-radius: 6px;
    user-select: text;
  }
  .note,
  .hint {
    font-size: 12.5px;
    color: var(--ink-muted);
    line-height: 1.5;
  }
  .hint {
    margin-top: 18px;
  }
</style>
