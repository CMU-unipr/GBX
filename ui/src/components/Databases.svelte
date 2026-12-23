<script lang="ts">
  // Set-up page of the reference databases: what each one is, its licence and
  // citation, where to get it. Nothing is downloaded by GBX.
  import { onMount } from 'svelte';
  import { isDesktop } from '../lib/api';
  import { app } from '../lib/store.svelte';
  import { openLink } from '../lib/update.svelte';
  import { CATALOG, dbs, addDb, removeDb, setVersion, searchWith, type CatalogEntry } from '../lib/databases.svelte';
  import { copyText } from '../lib/api';
  import HelpButton from './HelpButton.svelte';

  let dialog: HTMLDialogElement;
  let copied = $state('');
  onMount(() => dialog.showModal());
  const today = () => new Date().toISOString().slice(0, 10);

  async function add(source: CatalogEntry | null) {
    if (!isDesktop) return;
    const { open } = await import('@tauri-apps/plugin-dialog');
    const p = await open({ multiple: false, filters: [{ name: 'FASTA (also .gz)', extensions: ['fasta', 'fa', 'faa', 'fna', 'fas', 'ffn', 'lib', 'txt', 'gz'] }, { name: 'All files', extensions: ['*'] }] });
    if (typeof p !== 'string') return;
    addDb({ name: source?.name ?? p.split(/[\\/]/).pop() ?? p, path: p, added: today(), version: '', source: source?.id ?? '' });
  }
  async function cite(c: CatalogEntry) {
    await copyText(c.citation);
    copied = c.id;
    setTimeout(() => (copied = ''), 2000);
  }
  const LABEL = { ok: 'Free to use, cite the authors', ask: 'Check the terms on the site', restricted: 'Academic use; companies need permission' } as const;
</script>

<dialog bind:this={dialog} onclose={() => (dbs.open = false)} aria-labelledby="gbx-dbs-title">
  <header>
    <h2 id="gbx-dbs-title">Databases</h2>
    <HelpButton id="databases" />
  </header>
  <p class="hint">GBX can compare your genes with any FASTA file. It does not include or download databases: you get each file from its official site, so you always see its licence and have the latest release. Nothing is sent online.</p>

  <h3>My databases</h3>
  {#if !isDesktop}
    <p class="hint">In the browser version, choose the FASTA file directly in "Search the genes in my database". The desktop app remembers your files here.</p>
  {:else if !dbs.list.length}
    <p class="hint">No file yet. Add a FASTA file of yours (for example the proteins of a related strain, or your genes of interest), or one of the databases below after downloading it.</p>
  {:else}
    <div class="tbl"><table>
      <thead><tr><th>Name</th><th>Version or release date</th><th>Added</th><th>File</th><th></th></tr></thead>
      <tbody>
        {#each dbs.list as d (d.path)}
          <tr>
            <td><b>{d.name}</b></td>
            <td><input value={d.version} onchange={(e) => setVersion(d.path, e.currentTarget.value)} placeholder="e.g. 2026_01" aria-label="Version of {d.name}" /></td>
            <td class="num">{d.added}</td>
            <td class="ell dim" title={d.path}>{d.path}</td>
            <td class="act"><button onclick={() => searchWith(d)} disabled={!app.genome} title={app.genome ? 'Search the genes of the open genome in this file' : 'Open a genome first'}>Search…</button><button onclick={() => removeDb(d.path)} title="Forget this file (the file itself is not deleted)">Remove</button></td>
          </tr>
        {/each}
      </tbody>
    </table></div>
  {/if}
  {#if isDesktop}<p><button onclick={() => add(null)}>Add a FASTA file of mine…</button></p>{/if}

  <h3>Public databases you can download</h3>
  <div class="cards">
    {#each CATALOG as c (c.id)}
      <article>
        <div class="top"><b>{c.name}</b><span class="chip {c.status}">{LABEL[c.status]}</span></div>
        <p>{c.what}</p>
        <p class="dim">File to get: {c.file} · {c.size}</p>
        {#if c.note}<p class="note">{c.note}</p>{/if}
        <p class="dim cit">Cite: {c.citation}</p>
        <div class="row">
          <button onclick={() => openLink(c.site)} title={c.site}>Open the official site</button>
          <button onclick={() => openLink(c.licenceUrl)} title={c.licenceUrl}>Licence: {c.licenceName}</button>
          <button onclick={() => cite(c)}>{copied === c.id ? 'Copied' : 'Copy citation'}</button>
          {#if isDesktop}<button onclick={() => add(c)}>Add the downloaded file…</button>{/if}
        </div>
      </article>
    {/each}
  </div>
  <p class="hint">Releases change: note the version or the date of the file you downloaded (it is written in the Excel results). To update a database, download the new file from the site and add it again. Check the citation asked by each site when you publish.</p>
  <footer><span class="sp"></span><button class="primary" onclick={() => dialog.close()}>Close</button></footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(900px, calc(100 * var(--vw, 1vw) - 28px)); max-height: calc(100 * var(--vh, 1vh) - 28px); padding: 14px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); overflow: auto; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, footer, .row, .top { display: flex; align-items: center; gap: 8px; }
  header, .top { justify-content: space-between; }
  h2 { font-size: 15px; margin: 0; }
  h3 { font-size: 12.5px; margin: 14px 0 6px; color: var(--ink-muted); font-weight: 600; }
  p { margin: 4px 0; font-size: 12.5px; line-height: 1.4; }
  .hint, .dim { color: var(--ink-muted); }
  .cards { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
  article { border: 1px solid var(--line); border-radius: 8px; padding: 10px; }
  .row { flex-wrap: wrap; margin-top: 6px; }
  .cit { font-size: 12px; }
  .note { color: var(--warn, #9a5b00); }
  .chip { font-size: 11.5px; padding: 1px 8px; border-radius: 999px; border: 1px solid var(--line); white-space: nowrap; }
  .chip.ok { color: #1c7a4a; border-color: #1c7a4a; }
  .chip.ask, .chip.restricted { color: var(--warn, #9a5b00); border-color: currentColor; }
  .tbl { overflow: auto; border: 1px solid var(--line); border-radius: 8px; }
  table { border-collapse: collapse; width: 100%; font-size: 12.5px; }
  th { background: var(--panel); text-align: left; padding: 6px 8px; font-weight: 600; }
  td { padding: 4px 8px; border-top: 1px solid var(--line); white-space: nowrap; }
  td input { width: 130px; }
  .ell { max-width: 260px; overflow: hidden; text-overflow: ellipsis; }
  .act { display: flex; gap: 6px; }
  .num { font-variant-numeric: tabular-nums; }
  footer { margin-top: 10px; }
  .sp { flex: 1; }
  @media (max-width: 700px) { .cards { grid-template-columns: 1fr; } }
</style>
