<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import { app, currentRecord, notify, recordPlace, selectFeature, showRecord } from '../lib/store.svelte';
  import { call, saveText } from '../lib/api';
  import { bookmarkRecord, makeBookmark, type Bookmark } from '../lib/bookmarks';
  import { locusBlocks, locusComparisonTsv } from '../lib/locus-compare';
  import { kindStyle } from '../lib/colors';
  import { num } from '../lib/format';
  import type { FeatureLite } from '../lib/types';

  type Result = { annotations: { features: FeatureLite[]; truncated: boolean }; gc: number | null };
  let saved = $state<[Bookmark | null, Bookmark | null]>([null, null]);
  let results = $state<Result[] | null>(null);
  let busy = $state(false);
  let error = $state('');
  let request = 0;
  let loadedGenome: number | undefined;
  let loadedVersion = -1;
  const scale = $derived(Math.max(1, ...saved.map((item) => item ? item.end - item.start : 0)));

  $effect(() => {
    const id = app.genome?.id;
    const version = app.version;
    if (loadedGenome !== id) saved = [null, null];
    if (loadedGenome !== id || loadedVersion !== version) {
      request++;
      results = null;
      busy = false;
      error = '';
    }
    loadedGenome = id;
    loadedVersion = version;
  });

  function select(index: number, value: string) {
    saved[index] = value === '' ? null : app.bookmarks[Number(value)] ?? null;
    request++;
    busy = false;
    results = null;
    error = '';
  }

  function capture(index: number) {
    const record = currentRecord();
    if (!record) return;
    const region = app.region?.record === app.record ? app.region : null;
    const item = makeBookmark(region ? 'Selected region' : 'Visible window', record, region?.start ?? app.start, region?.end ?? app.end);
    if (!item) return;
    saved[index] = item;
    request++;
    busy = false;
    results = null;
    error = '';
  }

  async function compare() {
    const g = app.genome;
    const [a, b] = saved;
    if (!g || !a || !b) return;
    const id = ++request;
    const version = app.version;
    busy = true;
    results = null;
    error = '';
    try {
      const loaded = await Promise.all([a, b].map(async (window) => {
        const record = bookmarkRecord(window, g.records);
        if (record < 0) throw new Error('A locus does not match a uniquely named contig in the open assembly.');
        const args = { genomeId: g.id, record, start: window.start, end: window.end };
        const [annotations, gc] = await Promise.all([
          call<Result['annotations']>('get_features', args),
          g.records[record]?.hasSequence ? call<{ gc: number[] }>('get_gc', { ...args, bins: 1 }) : null,
        ]);
        const value = gc?.gc[0];
        return { annotations, gc: typeof value === 'number' && value >= 0 ? value : null };
      }));
      if (request === id && app.genome?.id === g.id && app.version === version) results = loaded;
    } catch (e) {
      if (request === id && app.genome?.id === g.id) error = e instanceof Error ? e.message : String(e);
    } finally {
      if (request === id) busy = false;
    }
  }

  function go(window: Bookmark) {
    const record = bookmarkRecord(window, app.genome?.records ?? []);
    if (record < 0) return;
    selectFeature(null);
    app.region = null;
    showRecord(record, window.start, window.end);
    recordPlace();
  }

  async function saveComparison() {
    if (!saved[0] || !saved[1] || !results) return;
    try {
      await saveText('GBX_locus_comparison.tsv', locusComparisonTsv([saved[0], saved[1]], results.map((r) => r.annotations.features)), 'tsv', 'TSV');
    } catch (e) {
      notify(`Cannot save comparison: ${e instanceof Error ? e.message : String(e)}`, 'error');
    }
  }
</script>

<section class="compare" aria-label="Compare loci">
  <header>
    <div><h3>Compare loci <HelpButton id="locus-compare" label="How it works" /></h3><p>Put two regions of this genome one above the other on the same scale, for example two copies of an operon, a gene cluster and its paralog, or a region before and after an insertion. Choose each region from your bookmarks or take the one on screen, then press Compare. It compares the annotation and GC, not the DNA sequence: it is not an alignment.</p></div>
    <div class="actions">
      <button class="primary" onclick={compare} disabled={!saved[0] || !saved[1] || busy}>{busy ? 'Loading…' : 'Compare'}</button>
      <button onclick={saveComparison} disabled={!results}>Export annotation TSV</button>
    </div>
  </header>
  {#if error}<p class="error" role="status">{error}</p>{/if}
  {#if results}<p class="scale">Shared scale · {num(scale)} bp across each full lane · genomic coordinates increase to the right</p>{/if}
  <div class="panes">
    {#each saved as window, i}
      <article>
        <h4>Locus {i === 0 ? 'A' : 'B'}</h4>
        <div class="actions">
          <select aria-label={`Bookmark for locus ${i === 0 ? 'A' : 'B'}`} value={window && app.bookmarks.includes(window) ? String(app.bookmarks.indexOf(window)) : ''} onchange={(e) => select(i, e.currentTarget.value)}>
            <option value="">Choose bookmark</option>
            {#each app.bookmarks as bookmark, index}<option value={String(index)}>{bookmark.label}</option>{/each}
          </select>
          <button onclick={() => capture(i)}>Use current locus</button>
        </div>
        {#if window}
          {@const result = results?.[i]}
          <p class="where"><strong>{window.label}</strong> · {window.record}:{num(window.start + 1)}–{num(window.end)} · {num(window.end - window.start)} bp</p>
          <button onclick={() => go(window)}>Open in browser</button>
          {#if result}
            {@const features = result.annotations.features}
            {@const blocks = locusBlocks(features, window, scale)}
            <p class="scale">{num(features.filter((f) => f.kind !== 'source').length)} annotations{result.annotations.truncated ? ' shown (engine limit reached)' : ''}{result.gc === null ? '' : ` · GC ${(result.gc * 100).toFixed(1)}%`}</p>
            {#each [1, -1, 0] as strand (strand)}
              {@const lane = blocks.filter((block) => strand === 0 ? block.strand === 0 : block.strand === strand)}
              {#if strand !== 0 || lane.length}
                <div class="lane-row">
                  <span>{strand > 0 ? '+' : strand < 0 ? '−' : '·'}</span>
                  <div class="lane" aria-hidden="true">
                    <div class="extent" style:width={`${(window.end - window.start) / scale * 100}%`}></div>
                    {#each lane.slice(0, 400) as block}
                      <i title={block.name} style:left={`${block.left}%`} style:width={`${block.width}%`} style:background={kindStyle(block.kind).fill}></i>
                    {/each}
                  </div>
                </div>
                {#if lane.length > 400}<p class="scale">Showing the first 400 annotation segments on this strand. Use a smaller region for more detail.</p>{/if}
              {/if}
            {/each}
            <details>
              <summary>Annotations</summary>
              <ul>
                {#each features.filter((f) => f.kind !== 'source').slice(0, 40) as f (f.id)}
                  <li>{f.locusTag || f.name || f.kind} · {f.kind} · {num(f.start + 1)}–{num(f.end)}</li>
                {/each}
              </ul>
              {#if features.filter((f) => f.kind !== 'source').length > 40}<p class="scale">First 40 listed here. Export to see all returned annotations.</p>{/if}
            </details>
          {/if}
        {/if}
      </article>
    {/each}
  </div>
</section>

<style>
  .compare { min-height: 0; overflow: auto; padding: 14px; }
  header, .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 7px; }
  header { justify-content: space-between; gap: 10px; }
  h3, h4 { margin: 0 0 5px; }
  p { color: var(--ink-muted); margin: 4px 0; }
  .panes { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 300px), 1fr)); gap: 10px; margin-top: 10px; }
  article { min-width: 0; padding: 10px; border: 1px solid var(--line); background: var(--panel); border-radius: 8px; }
  .where { overflow-wrap: anywhere; }
  .scale { font-size: 12px; }
  .lane-row { display: grid; grid-template-columns: 14px 1fr; align-items: center; margin: 5px 0; }
  .lane { height: 15px; position: relative; }
  .extent { position: absolute; inset: 0 auto 0 0; background: var(--surface); border: 1px solid var(--line); }
  .lane i { position: absolute; height: 9px; top: 3px; min-width: 1px; border-radius: 2px; }
  .error { color: var(--warn-ink); background: var(--warn-bg); padding: 7px; }
</style>
