<script lang="ts">
  // Select genes from a list of locus tags (pasted, or read from a text/CSV file):
  // they are ticked in the gene list and framed in the genome view.
  import { onMount, tick } from 'svelte';
  import { call, isDesktop, copyText } from '../lib/api';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';

  let {
    onapply,
    onclose,
  }: {
    onapply: (names: string[], add: boolean) => { found: number; missing: string[]; contigs: number };
    onclose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let area = $state<HTMLTextAreaElement>();
  let text = $state('');
  let add = $state(false);
  let fileName = $state('');
  let result = $state<{ found: number; missing: string[]; contigs: number } | null>(null);
  let fileInput = $state<HTMLInputElement>();

  onMount(async () => {
    dialog.showModal();
    await tick();
    area?.focus();
  });

  const HEADER = /^(locus[ _-]?tags?|gene( name)?s?|names?|ids?|old[ _]locus[ _]tag)$/i;

  /**
   * One name per line (a column copied from Excel, a .txt list), or several on a line
   * separated by spaces or commas. In a table (tabs/semicolons/commas and several
   * cells per line) only the first column is used.
   */
  export function parseNames(t: string): string[] {
    const lines = t.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
    const table = lines.length > 1 && lines.filter((l) => /[\t;]/.test(l) || (l.match(/,/g)?.length ?? 0) >= 2).length >= lines.length * 0.6;
    let names: string[];
    if (table) names = lines.map((l) => l.split(/[\t;,]/)[0]);
    else names = lines.flatMap((l) => l.split(/[\s,;|]+/));
    names = names.map((n) => n.trim().replace(/^["']|["']$/g, '').replace(/^>/, '')).filter(Boolean);
    if (names.length && HEADER.test(names[0])) names.shift();
    return [...new Set(names)];
  }

  const names = $derived(parseNames(text));

  async function openFile() {
    if (isDesktop) {
      const { open } = await import('@tauri-apps/plugin-dialog');
      const path = await open({ multiple: false, filters: [{ name: 'List of locus tags', extensions: ['txt', 'csv', 'tsv', 'tab', 'list', 'lst'] }, { name: 'All files', extensions: ['*'] }] });
      if (typeof path !== 'string') return;
      try {
        text = await call<string>('read_text', { path });
        fileName = path.split(/[\\/]/).pop() ?? path;
        result = null;
      } catch (e) {
        fileName = `Cannot read the file: ${e}`;
      }
    } else fileInput?.click();
  }

  async function fromInput() {
    const f = fileInput?.files?.[0];
    if (!f) return;
    text = await f.text();
    fileName = f.name;
    result = null;
  }

  function apply() {
    if (!names.length) return;
    result = onapply(names, add);
    if (!result.missing.length) dialog.close();
  }
</script>

<dialog bind:this={dialog} onclose={onclose} aria-labelledby="gbx-sel-title">
  <header>
    <h2 id="gbx-sel-title">Select genes from a list</h2>
    <HelpButton id="features" />
  </header>
  <p class="hint">
    Paste locus tags (or gene names), one per line or separated by spaces or commas, e.g. a column copied from Excel. Or open a text or CSV file: in a table only the first column is read. The genes are ticked in the list and framed in amber in the genome view; use ◀ ▶ to visit them one by one.
  </p>
  <textarea bind:this={area} bind:value={text} rows="9" spellcheck="false" placeholder={'TSY01_00035\nTSY01_00050\nTSY01_00120'} aria-label="Locus tags"></textarea>
  <div class="row">
    <button onclick={openFile}>Open a file…</button>
    <input bind:this={fileInput} type="file" accept=".txt,.csv,.tsv,.tab,.list,.lst,text/*" hidden onchange={fromInput} />
    {#if fileName}<span class="dim ell" title={fileName}>{fileName}</span>{/if}
    <span class="sp"></span>
    <span class="dim">{num(names.length)} {names.length === 1 ? 'name' : 'names'}</span>
  </div>
  <label class="add"><input type="checkbox" bind:checked={add} /> Add to the genes already selected (otherwise they replace them)</label>
  {#if result}
    <div class="res" role="status">
      <p><b>{num(result.found)} {result.found === 1 ? 'gene' : 'genes'} selected</b>{result.contigs > 1 ? ` on ${result.contigs} contigs` : ''}.
        {#if result.missing.length}{num(result.missing.length)} not found in this genome (check the spelling, or whether they belong to another genome or annotation version):{/if}</p>
      {#if result.missing.length}
        <p class="miss mono">{result.missing.slice(0, 60).join(', ')}{result.missing.length > 60 ? ` … and ${result.missing.length - 60} more` : ''}</p>
        <button class="sm" onclick={() => copyText(result!.missing.join('\n'))}>Copy the names not found</button>
      {/if}
    </div>
  {/if}
  <footer>
    <button onclick={() => dialog.close()}>{result ? 'Close' : 'Cancel'}</button>
    <button class="primary" onclick={apply} disabled={!names.length}>Select {names.length ? num(names.length) : ''} {names.length === 1 ? 'gene' : 'genes'}</button>
  </footer>
</dialog>

<style>
  dialog {
    color: var(--ink);
    background: var(--surface);
    width: min(560px, calc(100 * var(--vw, 1vw) - 28px));
    max-height: min(640px, calc(100 * var(--vh, 1vh) - 28px));
    padding: 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 16px 54px rgb(22 11 25 / 0.3);
  }
  dialog::backdrop {
    background: rgb(26 15 33 / 0.46);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 6px;
  }
  h2 {
    font-size: 15px;
    margin: 0;
  }
  .hint {
    margin: 0 0 8px;
    color: var(--ink-muted);
    font-size: 12.5px;
    line-height: 1.4;
  }
  textarea {
    width: 100%;
    box-sizing: border-box;
    font-family: var(--mono, ui-monospace, monospace);
    font-size: 12.5px;
    resize: vertical;
  }
  .row,
  footer {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }
  footer {
    justify-content: flex-end;
    margin-top: 12px;
  }
  .sp {
    flex: 1;
  }
  .dim {
    color: var(--ink-muted);
    font-size: 12px;
  }
  .ell {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 260px;
  }
  .add {
    display: flex;
    gap: 6px;
    align-items: center;
    margin-top: 8px;
    font-size: 12.5px;
  }
  .res {
    margin-top: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--panel);
    font-size: 12.5px;
  }
  .res p {
    margin: 0 0 6px;
  }
  .miss {
    max-height: 90px;
    overflow: auto;
    font-size: 12px;
    word-break: break-word;
  }
</style>
