<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import { standLine } from '../lib/stand-copy';
  import { app, notify, recordPlace, selectFeature, showRecord } from '../lib/store.svelte';
  import { bookmarkRecord, type Bookmark } from '../lib/bookmarks';
  import { rna } from '../lib/samples.svelte';
  import { tracks } from '../lib/tracks.svelte';
  import { pred } from '../lib/predict.svelte';
  import { findNotes } from '../lib/notebook';
  import { mangaArt } from '../lib/manga-art';
  import DetectiveBacterium from './DetectiveBacterium.svelte';
  const boardArt = mangaArt('board');

  let { onaction }: { onaction: (action: 'samples' | 'qc' | 'notebook' | 'compare' | 'regulation' | 'save') => void } = $props();
  const manga = $derived(app.settings.appearance === 'manga');
  const banter = $derived(manga && app.settings.standBanter);
  const completed = $derived(rna.samples.filter((sample) => sample.status === 'done').length);
  const queued = $derived(findNotes(app.notes, '', 'follow-up'));

  function jump(locus: Bookmark) {
    const record = bookmarkRecord(locus, app.genome?.records ?? []);
    if (record < 0) { notify('This locus does not match the open assembly.', 'error'); return; }
    selectFeature(null);
    app.region = null;
    showRecord(record, locus.start, locus.end);
    recordPlace();
  }
</script>

<section class="board" aria-label="Project overview">
  <header>
    <div>
      <h3>{banter ? 'The Morioh Case Board' : 'Project overview'} <HelpButton id="project-overview" /></h3>
      <p>The state of your work at a glance: what is loaded, what is unsaved and what you marked to follow up.</p>
      <p>{app.genome?.name} · {app.genome?.records.length ?? 0} sequences</p>
      {#if banter}<p class="quip">{standLine(app.settings.standLanguage, 'board')}</p>{/if}
    </div>
    {#if manga && app.settings.showArtwork}{#if boardArt}<img src={boardArt} width="480" height="320" alt="" loading="lazy" decoding="async" />{:else}<div class="mascot"><DetectiveBacterium /></div>{/if}{/if}
  </header>
  <div class="summary">
    <article>
      <h4>RNA-seq</h4>
      <p>{completed}/{rna.samples.length} scans ready</p>
      {#if rna.samples.some((s) => s.status === 'failed')}<p>Some scans failed. Review them in Sample QC.</p>{/if}
      <div class="actions"><button onclick={() => onaction('samples')}>Samples</button><button onclick={() => onaction('qc')}>Sample QC</button></div>
    </article>
    <article>
      <h4>Evidence</h4>
      <p>{tracks.list.length} tracks · {pred.evidence.length} regulatory observations</p>
      <div class="actions"><button onclick={() => onaction('regulation')}>Regulation</button><button onclick={() => onaction('compare')}>Compare loci</button></div>
    </article>
    <article>
      <h4>Project</h4>
      <p>{app.edits ? 'GenBank changes pending.' : 'No pending GenBank edits.'} {app.notesDirty ? 'Notebook changes pending.' : ''}</p>
      <div class="actions"><button class="primary" onclick={() => onaction('save')}>Save project</button></div>
    </article>
  </div>
  <div class="summary">
    <article>
      <h4>Follow-up · {queued.length}</h4>
      {#each queued.slice(0, 5) as note (note.id)}
        <button class="row" onclick={() => jump(note.locus)}><strong>{note.locus.label}</strong><small>{note.locus.record}:{note.locus.start + 1}–{note.locus.end}</small></button>
      {:else}
        <p>{banter ? standLine(app.settings.standLanguage, 'noLeads') : 'No notes marked for follow-up.'}</p>
      {/each}
      <div class="actions"><button onclick={() => onaction('notebook')}>Open notebook</button></div>
    </article>
    <article>
      <h4>Recent bookmarks · {app.bookmarks.length}</h4>
      {#each app.bookmarks.slice(-5).reverse() as bookmark}
        <button class="row" onclick={() => jump(bookmark)}><strong>{bookmark.label}</strong><small>{bookmark.record}:{bookmark.start + 1}–{bookmark.end}</small></button>
      {:else}
        <p>Bookmark a locus to jump back here.</p>
      {/each}
    </article>
  </div>
</section>

<style>
  .board { min-height: 0; overflow: auto; display: grid; align-content: start; gap: 9px; padding: 10px 12px; }
  header { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  h3, h4, p { margin: 0; overflow-wrap: anywhere; }
  p, small { color: var(--ink-muted); }
  .quip { font-style: italic; margin-top: 4px; }
  header img, .mascot { width: min(27%, 140px); height: auto; border-radius: 6px; flex: none; }
  .summary { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(150px, 100%), 1fr)); gap: 7px; }
  article { min-width: 0; display: grid; align-content: start; gap: 6px; padding: 8px; background: var(--panel); border: 1px solid var(--line); border-radius: 7px; }
  .actions { display: flex; flex-wrap: wrap; gap: 5px; }
  .row { display: grid; height: auto; gap: 2px; padding: 5px; white-space: normal; text-align: left; overflow-wrap: anywhere; }
  @media (max-height: 660px) { header img, .mascot { width: min(22%, 100px); } }
</style>
