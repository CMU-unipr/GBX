<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import { standLine } from '../lib/stand-copy';
  import { app, notify, recordPlace, selectFeature, showRecord, startLocusNote } from '../lib/store.svelte';
  import { bookmarkRecord, type Bookmark } from '../lib/bookmarks';
  import { findNotes, importNotebook, NOTE_STATUS, noteTags, notebookJson, notebookTsv, type LocusNote, type NoteStatus } from '../lib/notebook';
  import { saveText } from '../lib/api';
  import { num } from '../lib/format';
  import { mangaArt } from '../lib/manga-art';
  import DetectiveBacterium from './DetectiveBacterium.svelte';
  const notebookArt = mangaArt('notebook');

  const draft = $derived(app.noteDraft);
  let filter = $state('');
  let onlyVisible = $state(false);
  let importInput: HTMLInputElement;
  let importing = $state(false);
  let statusFilter = $state<NoteStatus | ''>('');
  let removed = $state<LocusNote | null>(null);
  let openedAssembly: number | undefined;
  const notes = $derived(findNotes(app.notes, filter, statusFilter).filter((note) =>
    !onlyVisible || (bookmarkRecord(note.locus, app.genome?.records ?? []) === app.record &&
      note.locus.start < app.end && note.locus.end > app.start)));

  const anime = $derived(app.settings.appearance === 'manga' && app.settings.showArtwork);
  const banter = $derived(app.settings.appearance === 'manga' && app.settings.standBanter);
  const position = (locus: Bookmark) => `${locus.record}:${num(locus.start + 1)}–${num(locus.end)}`;

  $effect(() => {
    const active = app.genome?.id;
    if (openedAssembly === active) return;
    openedAssembly = active;
    removed = null;
  });

  function revise(note: LocusNote) {
    app.noteDraft = {
      editing: note.id, locus: note.locus, label: note.locus.label,
      body: note.text, tags: note.tags.join(', '), status: note.status,
    };
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    const d = app.noteDraft;
    if (!d || !d.label.trim() || !d.body.trim()) return;
    if (bookmarkRecord(d.locus, app.genome?.records ?? []) < 0) return;
    const old = app.notes.find((note) => note.id === d.editing);
    const now = new Date().toISOString();
    const id = () => Array.from(crypto.getRandomValues(new Uint8Array(16)), (n) => n.toString(16).padStart(2, '0')).join('');
    const note: LocusNote = {
      id: old?.id ?? id(),
      locus: { ...d.locus, label: d.label.trim() },
      text: d.body.trim(), tags: noteTags(d.tags), status: d.status,
      createdAt: old?.createdAt ?? now, updatedAt: now,
    };
    app.notes = [...app.notes.filter((item) => item.id !== note.id), note];
    app.noteDraft = null;
    app.notesDirty = true;
    notify(banter ? `${standLine(app.settings.standLanguage, 'noteSaved')} Save the project to keep it.` : 'Note recorded. Save the project to keep it.');
  }

  function go(note: LocusNote) {
    const record = bookmarkRecord(note.locus, app.genome?.records ?? []);
    if (record < 0) return;
    selectFeature(null);
    app.region = null;
    showRecord(record, note.locus.start, note.locus.end);
    recordPlace();
  }

  async function importNotes(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = '';
    const genome = app.genome;
    if (!file || !genome || importing) return;
    if (file.size > 20_000_000) {
      notify('Notebook bundle exceeds the 20 MB project limit.', 'error');
      return;
    }
    importing = true;
    try {
      const text = await file.text();
      if (app.genome?.id !== genome.id) return;
      const result = importNotebook(text, genome.records, app.notes);
      if (result.added.length) {
        app.notes = [...app.notes, ...result.added];
        app.notesDirty = true;
      }
      notify(`Imported ${result.added.length} notes · ${result.duplicates} already present · ${result.conflicts} conflicts kept local · ${result.invalid} invalid.`);
    } catch (e) {
      notify(`Could not import notebook: ${e instanceof Error ? e.message : e}`, 'error');
    } finally { importing = false; }
  }

  async function shareNotebook() {
    if (!app.genome) return;
    try {
      const contents = notebookJson(notes, app.genome.records);
      if (new TextEncoder().encode(contents).length > 20_000_000) {
        notify('Notebook bundle exceeds 20 MB. Filter notes and export a smaller group.', 'error');
        return;
      }
      await saveText('GBX_locus_notebook.json', contents, 'json', 'GBX notebook');
    } catch (e) {
      notify(`Could not export notebook: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }

  async function exportNotes() {
    try {
      await saveText('GBX_locus_notes.tsv', notebookTsv(notes), 'tsv', 'TSV');
    } catch (e) {
      notify(`Could not export notebook: ${e instanceof Error ? e.message : e}`, 'error');
    }
  }
</script>

<section class="notebook" aria-label="Locus notebook">
  <header>
    <div><h3>Locus notebook <HelpButton id="locus-notebook" label="How it works" /></h3><p>Your lab notes attached to places in the genome: what you observed, tags, and what is still to do (status <i>Follow-up</i>). Click a note to go back to its region. Notes are saved with the project and can be shared as a file with colleagues working on the same genome.</p></div>
    <div class="actions">
      <button class="primary" onclick={startLocusNote} disabled={!!draft}>New note at current locus</button>
      <button onclick={exportNotes} disabled={!notes.length}>Export filtered TSV</button>
      <button onclick={shareNotebook} disabled={!notes.length}>Share filtered JSON</button>
      <button onclick={() => importInput?.click()} disabled={importing}>Import notebook JSON</button>
      <input type="file" accept=".json,application/json" hidden bind:this={importInput} onchange={importNotes} />
    </div>
  </header>
  {#if draft}
    <form onsubmit={save}>
      <strong>{draft.editing ? 'Edit note' : 'New note'} · {position(draft.locus)}</strong>
      <label>Title <input type="text" bind:value={draft.label} maxlength="160" required /></label>
      <label>Observation <textarea bind:value={draft.body} rows="4" maxlength="16000" required></textarea></label>
      <div class="actions">
        <label>Tags <input type="text" placeholder="Comma-separated" bind:value={draft.tags} maxlength="400" /></label>
        <label>Status <select bind:value={draft.status}>{#each NOTE_STATUS as item (item)}<option value={item}>{item}</option>{/each}</select></label>
      </div>
      <div class="actions"><button type="submit" class="primary" disabled={!draft.label.trim() || !draft.body.trim()}>Record note</button><button type="button" onclick={() => (app.noteDraft = null)}>Cancel</button></div>
    </form>
  {/if}
  {#if app.notes.length}
    <div class="actions">
      <input type="search" aria-label="Search notes" placeholder="Search title, tag or note" bind:value={filter} />
      <select aria-label="Filter note status" bind:value={statusFilter}><option value="">All statuses</option>{#each NOTE_STATUS as item (item)}<option value={item}>{item}</option>{/each}</select>
      <label class="inline"><input type="checkbox" bind:checked={onlyVisible} /> Visible window</label>
    </div>
  {/if}
  {#if removed}<div class="actions" role="status">Note removed. <button onclick={() => { if (removed) { app.notes = [...app.notes, removed]; app.notesDirty = true; } removed = null; }}>Undo</button></div>{/if}
  {#each notes as note (note.id)}
    <article>
      <h4>{note.locus.label}</h4>
      <small>{position(note.locus)} · {note.status}{note.tags.length ? ` · ${note.tags.join(', ')}` : ''}</small>
      <p class="note-text">{note.text}</p>
      <div class="actions">
        <button onclick={() => go(note)}>Open locus</button>
        <button onclick={() => revise(note)} disabled={!!draft}>Edit</button>
        <button onclick={() => { removed = note; app.notes = app.notes.filter((row) => row.id !== note.id); app.notesDirty = true; }} disabled={!!draft}>Remove</button>
      </div>
    </article>
  {:else}
    {#if !app.notes.length && !draft}
      <div class="empty">
        <div><h4>{banter ? standLine(app.settings.standLanguage, 'notebookEmpty') : 'Your notebook is empty.'}</h4><p>Start from the region on screen or select a smaller interval to record an observation.</p></div>
        {#if anime}{#if notebookArt}<img src={notebookArt} alt="" width="420" height="280" loading="lazy" decoding="async" />{:else}<div class="mascot"><DetectiveBacterium pose="read" /></div>{/if}{/if}
      </div>
    {:else if app.notes.length}
      <p>No notes match these filters.</p>
    {/if}
  {/each}
  <p>Save the .gbx project to keep your notes.</p>
</section>

<style>
  .notebook { min-height: 0; overflow: auto; display: grid; align-content: start; gap: 9px; padding: 12px; }
  header, .actions, .empty { display: flex; flex-wrap: wrap; align-items: center; gap: 7px; }
  header { justify-content: space-between; }
  h3, h4, p { margin: 0; }
  p, small { color: var(--ink-muted); }
  p { line-height: 1.4; }
  form, article, .empty { border: 1px solid var(--line); background: var(--panel); border-radius: 8px; padding: 9px; }
  form, article { display: grid; gap: 6px; }
  label { display: grid; gap: 3px; }
  label.inline { display: flex; align-items: center; gap: 4px; }
  textarea { font: inherit; color: var(--ink); background: var(--surface); width: 100%; padding: 6px; border: 1px solid var(--line); border-radius: 6px; resize: vertical; }
  input, textarea, h4, small { max-width: 100%; overflow-wrap: anywhere; }
  .note-text { white-space: pre-wrap; overflow-wrap: anywhere; }
  .empty { justify-content: space-between; }
  .empty img, .empty .mascot { width: min(100%, 170px); height: auto; border-radius: 6px; }
  @media (max-height: 660px) { .empty img, .empty .mascot { width: min(100%, 125px); } }
</style>
