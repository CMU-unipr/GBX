<script lang="ts">
  // The databases to search the genes in: public ones (downloaded on request
  // from their official sites) and the user's own FASTA files.
  import { onMount } from 'svelte';
  import { isDesktop, copyText } from '../lib/api';
  import { app } from '../lib/store.svelte';
  import { openLink } from '../lib/update.svelte';
  import { CATALOG, citation, dbs, addDb, removeDb, setVersion, searchWith, refreshFiles, download, stopDownload, checkRemote, isOutdated, databasesAreNew, MB, day, type CatalogEntry } from '../lib/databases.svelte';
  import HelpButton from './HelpButton.svelte';

  let dialog: HTMLDialogElement;
  let copied = $state('');
  let citeOpen = $state('');
  onMount(() => {
    dialog.showModal();
    databasesAreNew(true);
    void refreshFiles();
  });
  const today = () => new Date().toISOString().slice(0, 10);

  async function add(source: CatalogEntry | null) {
    if (!isDesktop) return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const p = await open({ multiple: false, filters: [{ name: 'FASTA (also .gz)', extensions: ['fasta', 'fa', 'faa', 'fna', 'fas', 'ffn', 'lib', 'txt', 'gz'] }, { name: 'All files', extensions: ['*'] }] });
    if (typeof p !== 'string') return;
    addDb({ name: source?.name ?? p.split(/[\\/]/).pop() ?? p, path: p, added: today(), version: '', source: source?.id ?? '' });
  }
  async function copy(id: string, text: string) {
    await copyText(text);
    copied = id;
    setTimeout(() => (copied = ''), 1800);
  }
  const TERMS = { ok: 'Free to use: cite the authors', ask: 'Read the terms on the site', restricted: 'Academic use only' } as const;
  const pct = (id: string) => { const f = dbs.files[id]; return f?.total ? Math.min(100, Math.round((100 * (f.received ?? 0)) / f.total)) : 0; };
</script>

<dialog bind:this={dialog} onclose={() => (dbs.open = false)} aria-labelledby="gbx-dbs-title">
  <header>
    <h2 id="gbx-dbs-title">Databases</h2>
    <span class="sp"></span>
    <HelpButton id="databases" />
    <button class="icon" onclick={() => dialog.close()} aria-label="Close">×</button>
  </header>
  <p class="lead">Compare the genes of your genome with known proteins. Download a database once; the search then runs on your computer and your sequences are never sent online.</p>

  <div class="cards">
    {#each CATALOG as c (c.id)}
      {@const f = dbs.files[c.id]}
      {@const r = dbs.remote[c.id]}
      {@const mine = dbs.list.find((d) => d.source === c.id)}
      <article class:have={f?.present || !!mine}>
        <div class="top">
          <h3>{c.name}</h3>
          {#if f?.present || mine}<span class="chip ok">✓ On this computer</span>{/if}
        </div>
        <p class="what">{c.what}</p>
        <p class="facts">
          {c.contents}{#if r?.bytes} · {MB(r.bytes)} to download{/if}{#if r?.modified} · on the site since {day(r.modified)}{/if}
        </p>

        {#if f?.running}
          <div class="progress" role="progressbar" aria-valuenow={pct(c.id)} aria-valuemin="0" aria-valuemax="100" aria-label="Downloading {c.name}"><i style:width="{pct(c.id)}%"></i></div>
          <div class="row"><span class="dim">Downloading… {MB(f.received) || '0 MB'}{f.total ? ` of ${MB(f.total)} (${pct(c.id)}%)` : ''}</span><span class="sp"></span><button onclick={() => stopDownload(c.id)}>Stop</button></div>
        {:else if f?.present}
          <p class="state">Downloaded on {day(f.downloaded)}{#if f.modified} · release of {day(f.modified)}{/if} · {MB(f.bytes)}
            {#if isOutdated(c.id)}<b class="new">A newer release is on the site.</b>{:else if r?.modified && !r.checking}<span class="dim">Up to date.</span>{/if}</p>
          <div class="row">
            <button class="primary" onclick={() => searchWith(f.path, `${c.name} (release of ${day(f.modified) || day(f.downloaded)})`)} disabled={!app.genome} title={app.genome ? '' : 'Open a genome first'}>Search my genes in it…</button>
            {#if isOutdated(c.id)}<button onclick={() => download(c.id)}>Download the new release{r?.bytes ? ` (${MB(r.bytes)})` : ''}</button>
            {:else}<button onclick={() => checkRemote(c.id)} disabled={r?.checking}>{r?.checking ? 'Checking…' : 'Check for a new release'}</button>{/if}
          </div>
        {:else if c.direct}
          <div class="row">
            <button class="primary" onclick={() => download(c.id)}>Download{r?.bytes ? ` (${MB(r.bytes)})` : ''}</button>
            {#if !r?.bytes}<button onclick={() => checkRemote(c.id)} disabled={r?.checking}>{r?.checking ? 'Asking the site…' : 'How big is it?'}</button>{/if}
            <button class="link" onclick={() => openLink(c.site)}>Official download page</button>
          </div>
        {:else}
          <div class="row">
            <button class="primary" onclick={() => openLink(c.site)}>Open the download page</button>
            {#if isDesktop}<button onclick={() => add(c)}>Add the downloaded file…</button>{/if}
            {#if mine}<button onclick={() => searchWith(mine.path, mine.name)} disabled={!app.genome}>Search my genes in it…</button>{/if}
          </div>
        {/if}
        {#if f?.error && f.error !== 'stopped' && !f.running}<p class="err">{f.error}.</p>{/if}
        {#if r?.error}<p class="err">Cannot ask the site: {r.error}.</p>{/if}
        {#if c.note}<p class="note">{c.note}</p>{/if}

        <p class="legal">
          <span class="terms {c.status}">{TERMS[c.status]}</span>
          <button class="link" onclick={() => openLink(c.licenceUrl)} title={c.licenceUrl}>Licence: {c.licenceName}</button>
          <button class="link" onclick={() => (citeOpen = citeOpen === c.id ? '' : c.id)} aria-expanded={citeOpen === c.id}>How to cite</button>
        </p>
        {#if citeOpen === c.id}
          <p class="cite">{citation(c)} <button class="link" onclick={() => copy(c.id, citation(c))}>{copied === c.id ? 'Copied' : 'Copy'}</button></p>
        {/if}
      </article>
    {/each}

    <article class="own">
      <div class="top"><h3>Your own sequences</h3></div>
      <p class="what">Any FASTA file with many sequences, proteins or DNA: the proteins of a related strain, a list of genes you study, a database not listed here.</p>
      {#if dbs.list.length}
        <ul class="mine">
          {#each dbs.list as d (d.path)}
            <li>
              <b title={d.path}>{d.name}</b>
              <input value={d.version} onchange={(e) => setVersion(d.path, e.currentTarget.value)} placeholder="version or date" aria-label="Version of {d.name}" title="Written in your results, so you know which release you used" />
              <button onclick={() => searchWith(d.path, d.version ? `${d.name} (${d.version})` : d.name)} disabled={!app.genome} title={app.genome ? '' : 'Open a genome first'}>Search…</button>
              <button class="icon sm" onclick={() => removeDb(d.path)} aria-label="Forget {d.name}" title="Forget this file (the file itself is not deleted)">×</button>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="row">
        {#if isDesktop}<button onclick={() => add(null)}>Add a FASTA file…</button>{:else}<span class="dim">In the browser version, choose your file directly in "Search the genes in my database".</span>{/if}
      </div>
    </article>
  </div>

  <footer>
    {#if dbs.folder}<span class="dim">Downloads are kept in <span class="path">{dbs.folder}</span></span><button class="link" onclick={() => copy('folder', dbs.folder)}>{copied === 'folder' ? 'Copied' : 'Copy path'}</button>{/if}
    <span class="sp"></span>
    <span class="dim">GBX never downloads or updates anything by itself.</span>
  </footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(1040px, calc(100 * var(--vw, 1vw) - 28px)); max-height: calc(100 * var(--vh, 1vh) - 28px); padding: 16px 18px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); overflow: auto; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, footer, .row, .top { display: flex; align-items: center; gap: 8px; }
  h2 { font-size: 17px; margin: 0; }
  h3 { font-size: 14.5px; margin: 0; }
  p { margin: 0; font-size: 12.5px; line-height: 1.45; }
  .lead { margin: 4px 0 12px; font-size: 13px; color: var(--ink-muted); max-width: 78ch; }
  .cards { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 320px), 1fr)); gap: 10px; }
  article { display: flex; flex-direction: column; gap: 6px; border: 1px solid var(--line); border-radius: 10px; padding: 12px; background: var(--panel); }
  article.have { border-color: color-mix(in srgb, #1c7a4a 55%, var(--line)); }
  .top { justify-content: space-between; }
  .what { min-height: 3.6em; }
  .facts, .dim, .state { color: var(--ink-muted); }
  .facts { font-size: 12px; }
  .row { flex-wrap: wrap; margin-top: 2px; }
  .sp { flex: 1; }
  .chip { font-size: 11.5px; padding: 1px 8px; border-radius: 999px; white-space: nowrap; }
  .chip.ok { color: #1c7a4a; border: 1px solid currentColor; }
  .note { color: var(--ink-muted); font-size: 12px; }
  .new { color: var(--warn, #9a5b00); margin-left: 4px; }
  .err { color: var(--danger, #c0392b); }
  .legal { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 12px; margin-top: auto; padding-top: 6px; border-top: 1px solid var(--line); font-size: 12px; }
  .terms.ok { color: #1c7a4a; }
  .terms.ask, .terms.restricted { color: var(--warn, #9a5b00); }
  .cite { font-size: 12px; color: var(--ink-muted); }
  .link { background: none; border: 0; padding: 0; min-height: 0; height: auto; color: var(--accent); text-decoration: underline; cursor: pointer; font: inherit; font-size: 12px; }
  .progress { height: 8px; border-radius: 4px; background: var(--line); overflow: hidden; }
  .progress i { display: block; height: 100%; background: var(--accent); transition: width 0.3s; }
  .mine { list-style: none; margin: 0; padding: 0; display: grid; gap: 5px; }
  .mine li { display: flex; align-items: center; gap: 6px; font-size: 12.5px; }
  .mine b { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .mine input { width: 120px; }
  footer { margin-top: 12px; font-size: 12px; flex-wrap: wrap; }
  .path { font-family: var(--mono, ui-monospace, monospace); color: var(--ink); }
</style>
