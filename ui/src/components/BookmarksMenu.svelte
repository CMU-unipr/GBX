<script lang="ts">
  import { layoutRect, viewport } from '../lib/ui-scale.svelte';
  import { standLine } from '../lib/stand-copy';
  import { app, currentRecord, notify, recordPlace, selectFeature, showRecord } from '../lib/store.svelte';
  import { bookmarkRecord, makeBookmark, type Bookmark } from '../lib/bookmarks';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  let open = $state(false);
  let name = $state('');
  let trigger: HTMLButtonElement;
  let input: HTMLInputElement;
  let left = $state(0);
  let top = $state(0);

  function positionMenu() {
    if (!trigger) return;
    const rect = layoutRect(trigger);
    const width = Math.min(390, viewport().w - 24);
    left = Math.max(12, Math.min(rect.right - width, viewport().w - width - 12));
    top = Math.min(rect.bottom + 8, Math.max(12, viewport().h - 190));
  }

  function close() {
    open = false;
    trigger?.focus();
  }
  const valid = $derived(Boolean(app.genome && currentRecord()));
  let genomeId: number | undefined;
  $effect(() => {
    const id = app.genome?.id;
    if (id !== genomeId) {
      open = false;
      name = '';
      genomeId = id;
    }
  });

  function add(event: SubmitEvent) {
    event.preventDefault();
    const record = currentRecord();
    if (!record) return;
    const region = app.region?.record === app.record ? app.region : null;
    const start = region?.start ?? app.start;
    const end = region?.end ?? app.end;
    const label = name.trim() || `${record.name}:${num(Math.floor(start) + 1)}–${num(Math.ceil(end))}`;
    const item = makeBookmark(label, record, start, end);
    if (!item || bookmarkRecord(item, app.genome?.records ?? []) < 0) {
      notify('This bookmark requires a uniquely named contig and a valid region.', 'error');
      return;
    }
    const duplicate = app.bookmarks.some((bookmark) =>
      bookmark.record === item.record && bookmark.start === item.start && bookmark.end === item.end &&
      bookmark.label === item.label,
    );
    if (!duplicate) app.bookmarks = [...app.bookmarks, item];
    const added = (app.settings.appearance !== 'manga' || !app.settings.standBanter) ? 'Bookmark added.' : standLine(app.settings.standLanguage, 'bookmarkSaved');
    notify(duplicate ? 'Bookmark already exists' : `${added} Save project to keep it.`);
    name = '';
    input?.focus();
  }

  function go(bookmark: Bookmark) {
    const record = bookmarkRecord(bookmark, app.genome?.records ?? []);
    if (record < 0) return notify('Bookmark does not match the open assembly.', 'error');
    selectFeature(null);
    app.region = null;
    showRecord(record, bookmark.start, bookmark.end);
    recordPlace();
    close();
  }
</script>

<svelte:window onresize={() => { if (open) positionMenu(); }} />

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="bookmarks" onkeydown={(event) => {
  if (!open || event.key !== 'Escape') return;
  event.preventDefault();
  event.stopPropagation();
  close();
}}>
  <button bind:this={trigger} onclick={() => { if (!open) positionMenu(); open = !open; }} aria-expanded={open} aria-controls="gbx-bookmarks">
    Bookmarks{app.bookmarks.length ? ` (${app.bookmarks.length})` : ''}
  </button>
  <div id="gbx-bookmarks" class="bookmark-menu" hidden={!open} style:left={`${left}px`} style:top={`${top}px`} style:max-height={`calc(calc(100 * var(--vh, 1vh)) - ${top + 12}px)`}>
    <form onsubmit={add}>
      <input type="text" bind:this={input} bind:value={name} maxlength="120" placeholder="Bookmark name (optional)" aria-label="Bookmark name" />
      <button class="primary" type="submit" disabled={!valid}>{app.region ? 'Pin selection' : 'Pin view'}</button>
      <button class="icon" type="button" aria-label="Close bookmarks" onclick={close}>×</button>
    </form>
    {#if app.bookmarks.length}
      <ul>
        {#each app.bookmarks as bookmark, index}
          <li>
            <button class="jump" onclick={() => go(bookmark)}>
              <strong>{bookmark.label}</strong><small>{bookmark.record}:{num(bookmark.start + 1)}–{num(bookmark.end)}</small>
            </button>
            <button class="icon" aria-label={`Remove bookmark ${bookmark.label}`} onclick={() => {
              app.bookmarks = app.bookmarks.filter((_, i) => i !== index);
              input?.focus();
            }}>×</button>
          </li>
        {/each}
      </ul>
    {/if}
    <p>A bookmark remembers a place of the genome (the selection, or the whole view when nothing is selected). Save the .gbx project to keep bookmarks. <HelpButton id="bookmarks" /></p>
  </div>
</div>

<style>
  .bookmarks { position: relative; }
  .bookmark-menu {
    position: fixed;
    z-index: 31;
    width: min(390px, calc(calc(100 * var(--vw, 1vw)) - 24px));
    overflow: auto;
    padding: 10px;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgb(15 8 25 / 0.2);
  }
  form, li { display: flex; align-items: center; gap: 7px; }
  form input, .jump { flex: 1; min-width: 0; }
  ul { list-style: none; padding: 0; margin: 8px 0 0; max-height: 260px; overflow-y: auto; }
  li { border-top: 1px solid var(--line); padding-block: 4px; }
  .jump { text-align: left; height: auto; min-height: 38px; padding-block: 4px; }
  .jump strong, .jump small { display: block; overflow: hidden; text-overflow: ellipsis; }
  .jump small, p { color: var(--ink-muted); }
  p { font-size: 12px; margin: 8px 0 0; }
</style>
