<script lang="ts">
  // Genes of the open genome against a FASTA database of the user, or against
  // another open genome (with reciprocal best hits: shared and unique genes).
  import { onMount } from 'svelte';
  import { app, focusFeature, notify, recordPlace } from '../lib/store.svelte';
  import { call, isDesktop, saveText, saveXlsx } from '../lib/api';
  import { tools, dbHits, hitsKey } from '../lib/tools.svelte';
  import { picks, setPicks } from '../lib/selection.svelte';
  import { slug } from '../lib/figure';
  import { num } from '../lib/format';
  import { dbs, useDb, ready, refreshFiles } from '../lib/databases.svelte';
  import { refLines } from '../lib/references';
  import HelpButton from './HelpButton.svelte';

  interface Hit { hit: string; description: string; identity: number; alnLen: number; mismatches: number; gaps: number; qStart: number; qEnd: number; sStart: number; sEnd: number; qCov: number; sCov: number; evalue: number; bits: number; reciprocal: boolean | null; subjectLen: number }
  interface Row { id: number; label: string; gene: string; product: string; length: number; hits: Hit[] }
  interface Result { rows: Row[]; queried: number; withHit: number; molecule: 'protein' | 'dna'; database: { name: string; sequences: number; letters: number }; settings: { evalue: number; minIdentity: number; minCoverage: number } }

  let dialog: HTMLDialogElement;
  let source = $state<'file' | 'genome'>('file');
  let dbPath = $state(useDb.path);
  let dbText = $state('');
  let dbName = $state(useDb.name);
  let others = $state<{ id: number; name: string }[]>([]);
  let target = $state<number | null>(null);
  let evalueText = $state('1e-30');
  let minIdentity = $state(0);
  let minCoverage = $state(0);
  let onlyPicked = $state(picks.ids.length > 0);
  let busy = $state(false);
  let seconds = $state(0);
  let error = $state('');
  let res = $state<Result | null>(null);
  let show = $state<'all' | 'hit' | 'none'>('all');
  let open = $state<number | null>(null);

  onMount(() => {
    dialog.showModal();
    useDb.path = ''; useDb.name = '';
    void refreshFiles();
    void call<{ id: number; name: string }[]>('list_genomes').then((l) => {
      others = l.filter((x) => x.id !== app.genome?.id);
      target = others[0]?.id ?? null;
    }).catch(() => {});
  });

  async function choose() {
    if (!isDesktop) return;
    const { open: pick } = await import('@tauri-apps/plugin-dialog');
    const p = await pick({ multiple: false, filters: [{ name: 'FASTA (proteins or DNA)', extensions: ['fasta', 'fa', 'faa', 'fna', 'fas', 'ffn', 'txt'] }, { name: 'All files', extensions: ['*'] }] });
    if (typeof p === 'string') { dbPath = p; dbName = p.split(/[\\/]/).pop() ?? p; }
  }
  async function picked(e: Event) {
    const f = (e.currentTarget as HTMLInputElement).files?.[0];
    if (!f) return;
    dbText = await f.text();
    dbName = f.name;
  }
  const canRun = $derived(source === 'genome' ? target !== null : !!(dbPath || dbText));

  // progress of the running search, read from the engine once a second
  let done = $state(0), total = $state(0), stopping = $state(false);
  const left = $derived.by(() => {
    if (!busy || done < 8 || !total || seconds < 3) return '';
    const s = Math.round((seconds * (total - done)) / done);
    return s < 90 ? `about ${Math.max(5, Math.round(s / 5) * 5)} s left` : s < 5400 ? `about ${Math.round(s / 60)} min left` : `about ${(s / 3600).toFixed(1)} h left`;
  });
  async function stop() {
    stopping = true;
    await call('db_search_stop').catch(() => {});
  }
  const elapsed = (s: number) => (s < 60 ? `${s} s` : `${Math.floor(s / 60)} min ${s % 60} s`);

  async function run() {
    const g = app.genome;
    if (!g || !canRun) return;
    const evalue = Number(evalueText.replace(',', '.'));
    if (!(evalue >= 0)) { error = 'The E-value threshold is not a number: write for example 1e-30 or 0.001.'; return; }
    busy = true; error = ''; res = null; seconds = 0; done = 0; total = 0; stopping = false;
    const t0 = Date.now(), tick = setInterval(() => {
      seconds = Math.round((Date.now() - t0) / 1000);
      void call<{ done: number; total: number }>('db_search_progress').then((p) => { done = p.done; total = p.total; }).catch(() => {});
    }, 1000);
    try {
      res = await call<Result>('db_search', {
        genomeId: g.id, ids: onlyPicked ? picks.ids : [], evalue, minIdentity, minCoverage, maxHits: 5, threads: app.settings.threads || undefined,
        ...(source === 'genome' ? { targetGenome: target, reciprocal: true } : dbPath ? { dbPath } : { dbFasta: dbText }),
      });
      if (source === 'file') res.database.name = dbName || res.database.name;
      if (stopping) { res = null; error = 'Search stopped: no results were kept.'; return; }
      const byId: typeof dbHits.byId = {};
      for (const r of res.rows) if (r.hits.length) byId[r.id] = { hit: r.hits[0].hit, description: r.hits[0].description, identity: r.hits[0].identity };
      dbHits.byId = byId; dbHits.name = res.database.name; dbHits.key = hitsKey();
    } catch (e) {
      error = String(e instanceof Error ? e.message : e);
    } finally {
      clearInterval(tick); busy = false;
    }
  }

  const best = (r: Row) => r.hits[0] ?? null;
  const shown = $derived((res?.rows ?? []).filter((r) => show === 'all' || (show === 'hit') === !!r.hits.length));
  const shared = $derived((res?.rows ?? []).filter((r) => best(r)?.reciprocal).length);
  const ev = (e: number) => (e === 0 ? '0' : e < 0.001 ? e.toExponential(0) : e.toFixed(3));
  const unit = $derived(res?.molecule === 'dna' ? 'nt' : 'aa');

  function go(r: Row) {
    const g = app.genome!;
    void call<{ feature: { id: number; record: number; start: number; end: number } }>('get_feature', { genomeId: g.id, featureId: r.id }).then((d) => {
      focusFeature(d.feature); recordPlace(); app.detailOpen = true; dialog.close();
    }).catch(() => {});
  }
  function selectHits() {
    const ids = (res?.rows ?? []).filter((r) => (show === 'none' ? !r.hits.length : r.hits.length)).map((r) => r.id);
    setPicks(ids);
    notify(`${num(ids.length)} genes selected: they are highlighted in the view and ticked in the Gene list`);
    dialog.close();
  }
  const base = () => `${slug(app.genome?.name ?? 'genome')}_vs_${slug(res?.database.name ?? 'database')}`;
  const settingsRows = () => {
    const r = res!;
    return [['Genome', app.genome?.name ?? ''], ['Database', r.database.name], ['Sequences in the database', r.database.sequences], ['Letters in the database', r.database.letters], ['Compared as', r.molecule === 'dna' ? 'DNA against DNA' : 'protein against protein'], ['E-value at most', r.settings.evalue], ['Identity at least (%)', r.settings.minIdentity], ['Gene covered at least (%)', r.settings.minCoverage], ['Genes searched', r.queried], ['Genes with a hit', r.withHit], ...(source === 'genome' ? [['Reciprocal best hits (shared genes)', shared]] : []), ['Program', 'GBX built-in search (seeded Smith-Waterman, BLOSUM62 for proteins)'], ...refLines('smith1981', 'henikoff1992', 'karlin1990', ...(source === 'genome' ? ['tatusov1997', 'moreno2008'] : [])).map((x, i) => [i ? '' : 'Method references', x]), ['Note', 'A similar sequence suggests a similar function; it does not prove it.'], ['Date', new Date().toISOString().slice(0, 10)]] as (string | number)[][];
  };
  async function excel() {
    const r = res!;
    const h = ['Locus tag', 'Gene', 'Product', `Length (${unit})`, 'Best hit', 'Hit description', 'Identity %', 'Alignment length', 'Gene covered %', 'Hit covered %', 'E-value', 'Bit score', ...(source === 'genome' ? ['Reciprocal best hit'] : [])];
    const line = (q: Row, x: Hit | null) => [q.label, q.gene, q.product, q.length, x?.hit ?? '', x?.description ?? '', x ? +x.identity.toFixed(1) : null, x?.alnLen ?? null, x ? +x.qCov.toFixed(1) : null, x ? +x.sCov.toFixed(1) : null, x ? x.evalue : null, x ? +x.bits.toFixed(1) : null, ...(source === 'genome' ? [x ? (x.reciprocal ? 'yes' : 'no') : ''] : [])];
    const all = r.rows.flatMap((q) => q.hits.map((x) => line(q, x)));
    await saveXlsx(`${base()}.xlsx`, 'Best hit per gene', h, r.rows.map((q) => line(q, best(q))), [['All hits', h, all], ['Without hit', ['Locus tag', 'Gene', 'Product', `Length (${unit})`], r.rows.filter((q) => !q.hits.length).map((q) => [q.label, q.gene, q.product, q.length])], ['Settings', ['Setting', 'Value'], settingsRows()]]);
  }
  async function tabular() {
    const lines = res!.rows.flatMap((q) => q.hits.map((x) => [q.label, x.hit, x.identity.toFixed(3), x.alnLen, x.mismatches, x.gaps, x.qStart, x.qEnd, x.sStart, x.sEnd, x.evalue === 0 ? '0.0' : x.evalue.toExponential(2), x.bits.toFixed(1)].join('\t')));
    await saveText(`${base()}.tsv`, lines.join('\n') + '\n', 'tsv', 'BLAST tabular (outfmt 6)');
  }
</script>

<dialog bind:this={dialog} onclose={() => (tools.dbOpen = false)} aria-labelledby="gbx-db-title">
  <header>
    <h2 id="gbx-db-title">Search the genes in a database</h2>
    <HelpButton id="db-search" />
  </header>
  <p class="hint">Every gene of this genome is compared with your sequences, on this computer: nothing is sent online. You get the best hit of each gene above your thresholds; the hits also appear as a column in the Genes list and as a teal line under the genes in the view.</p>
  <div class="opts">
    <label><input type="radio" bind:group={source} value="file" /> My FASTA file</label>
    <label title={others.length ? '' : 'Open a second genome to compare the two'}><input type="radio" bind:group={source} value="genome" disabled={!others.length} /> Another open genome</label>
    {#if source === 'file'}
      {#if ready().length}<select aria-label="Databases on this computer" onchange={(e) => { const d = ready().find((x) => x.path === e.currentTarget.value); if (d) { dbPath = d.path; dbText = ''; dbName = d.label; } }}><option value="">Databases on this computer…</option>{#each ready() as d (d.path)}<option value={d.path} selected={d.path === dbPath}>{d.label}</option>{/each}</select>{/if}
      {#if isDesktop}<button onclick={choose}>Choose file…</button>{:else}<input type="file" accept=".fasta,.fa,.faa,.fna,.fas,.ffn,.txt" onchange={picked} aria-label="FASTA file" />{/if}
      <span class="dim ell">{dbPath || isDesktop ? dbName || 'proteins or DNA, many sequences in one file' : dbName ? '' : 'proteins or DNA, many sequences in one file'}</span>
    {:else}
      <select bind:value={target} aria-label="Genome to compare with">{#each others as o (o.id)}<option value={o.id}>{o.name}</option>{/each}</select>
      <span class="dim">proteins; shared genes = best hit in both directions</span>
    {/if}
  </div>
  <div class="opts">
    <label title="Chance of finding such a match by accident: smaller is stricter">E-value at most <input class="w" bind:value={evalueText} /></label>
    <label>Identity at least <input class="n" type="number" min="0" max="100" bind:value={minIdentity} /> %</label>
    <label title="Share of the gene that is aligned with the hit">Gene covered at least <input class="n" type="number" min="0" max="100" bind:value={minCoverage} /> %</label>
    {#if picks.ids.length}<label><input type="checkbox" bind:checked={onlyPicked} /> only the {num(picks.ids.length)} selected genes</label>{/if}
    <button class="link" onclick={() => { dialog.close(); dbs.open = true; }}>Get a database (Swiss-Prot, TCDB, MEROPS…)</button>
    <span class="sp"></span>
    {#if busy}<button onclick={stop} disabled={stopping}>{stopping ? 'Stopping…' : 'Stop'}</button>{/if}
    <button class="primary" onclick={run} disabled={busy || !canRun}>{busy ? 'Searching…' : 'Search'}</button>
  </div>
  {#if busy}
    <div class="progress" role="progressbar" aria-valuemin="0" aria-valuemax={total || 1} aria-valuenow={done} aria-label="Search progress"><i style:width="{total ? (100 * done) / total : 0}%"></i></div>
    <p class="hint">{#if total}{num(done)} of {num(total)} genes compared · {elapsed(seconds)} so far{left ? ` · ${left}` : ''}{:else}Reading the database… {elapsed(seconds)}{/if}. You can keep using GBX only after it ends; Stop cancels it. The time depends on the size of the database and on the processor (cores are set in Settings).</p>
  {/if}
  {#if error}<p class="err">{error}</p>{/if}

  {#if res}
    <div class="opts">
      <b>{num(res.withHit)} of {num(res.queried)} genes have a hit</b>
      <span class="dim">in {res.database.name} ({num(res.database.sequences)} {res.molecule === 'dna' ? 'DNA' : 'protein'} sequences)</span>
      {#if source === 'genome'}<span class="dim">· {num(shared)} shared (reciprocal), {num(res.queried - shared)} without a clear partner</span>{/if}
      <span class="sp"></span>
      <select bind:value={show} aria-label="Rows to show"><option value="all">All genes</option><option value="hit">With a hit</option><option value="none">Without hit</option></select>
    </div>
    <div class="tbl">
      <table>
        <thead><tr><th>Gene</th><th>Product</th><th>Best hit</th><th class="r">Identity</th><th class="r">Covered</th><th class="r">E-value</th><th class="r">Score</th>{#if source === 'genome'}<th>Both ways</th>{/if}<th></th></tr></thead>
        <tbody>
          {#each shown.slice(0, 600) as r (r.id)}
            {@const b = best(r)}
            <tr class:none={!b}>
              <td class="mono"><button class="link" onclick={() => go(r)} title="Show this gene in the genome">{r.label}</button>{r.gene ? ` ${r.gene}` : ''}</td>
              <td class="ell" title={r.product}>{r.product}</td>
              {#if b}
                <td class="ell" title={`${b.hit} ${b.description}`}><span class="mono">{b.hit}</span> {b.description}</td>
                <td class="r num">{b.identity.toFixed(1)}%</td><td class="r num">{b.qCov.toFixed(0)}%</td><td class="r num">{ev(b.evalue)}</td><td class="r num">{b.bits.toFixed(0)}</td>
                {#if source === 'genome'}<td>{b.reciprocal ? 'yes' : 'no'}</td>{/if}
                <td>{#if r.hits.length > 1}<button class="link" onclick={() => (open = open === r.id ? null : r.id)}>{open === r.id ? 'hide' : `+${r.hits.length - 1}`}</button>{/if}</td>
              {:else}
                <td class="dim" colspan={source === 'genome' ? 7 : 6}>no hit above the thresholds</td>
              {/if}
            </tr>
            {#if open === r.id}
              {#each r.hits.slice(1) as x (x.hit + x.sStart)}
                <tr class="more"><td></td><td></td><td class="ell" title={`${x.hit} ${x.description}`}><span class="mono">{x.hit}</span> {x.description}</td><td class="r num">{x.identity.toFixed(1)}%</td><td class="r num">{x.qCov.toFixed(0)}%</td><td class="r num">{ev(x.evalue)}</td><td class="r num">{x.bits.toFixed(0)}</td>{#if source === 'genome'}<td></td>{/if}<td></td></tr>
              {/each}
            {/if}
          {/each}
        </tbody>
      </table>
      {#if shown.length > 600}<p class="dim pad">The first 600 of {num(shown.length)} rows are shown: the Excel file has all of them.</p>{/if}
    </div>
  {/if}
  <footer>
    <button onclick={excel} disabled={!res}>Save as Excel…</button>
    <button onclick={tabular} disabled={!res?.withHit} title="The 12 columns of BLAST -outfmt 6, for other programs">Save BLAST table…</button>
    <button onclick={selectHits} disabled={!res} title="Tick and highlight in the genome view the genes with a hit (or those without, if you show only those)">Select {show === 'none' ? 'genes without hit' : 'genes with a hit'}</button>
    <span class="sp"></span>
    <button onclick={() => dialog.close()}>Close</button>
  </footer>
</dialog>

<style>
  dialog { color: var(--ink); background: var(--surface); width: min(1080px, calc(100 * var(--vw, 1vw) - 28px)); max-height: min(800px, calc(100 * var(--vh, 1vh) - 28px)); padding: 14px; border: 1px solid var(--line); border-radius: 12px; box-shadow: 0 16px 54px rgb(22 11 25 / 0.3); display: flex; flex-direction: column; }
  dialog:not([open]) { display: none; }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header, .opts, footer { display: flex; align-items: center; gap: 8px; }
  header { justify-content: space-between; }
  h2 { font-size: 15px; margin: 0; }
  .hint { margin: 6px 0 8px; color: var(--ink-muted); font-size: 12.5px; line-height: 1.4; }
  .opts { font-size: 12.5px; flex-wrap: wrap; margin-bottom: 8px; }
  .sp { flex: 1; }
  .w { width: 76px; }
  .n { width: 58px; }
  .tbl { overflow: auto; min-height: 120px; border: 1px solid var(--line); border-radius: 8px; }
  table { border-collapse: collapse; width: 100%; font-size: 12.5px; }
  th { position: sticky; top: 0; background: var(--panel); text-align: left; padding: 6px 8px; font-weight: 600; }
  td { padding: 4px 8px; border-top: 1px solid var(--line); white-space: nowrap; }
  .ell { max-width: 300px; overflow: hidden; text-overflow: ellipsis; }
  .mono { font-family: var(--mono, ui-monospace, monospace); }
  .num { font-variant-numeric: tabular-nums; }
  .r { text-align: right; }
  .dim, tr.none td { color: var(--ink-muted); }
  tr.more td { border-top: 0; color: var(--ink-muted); }
  .pad { padding: 10px; }
  .err { color: var(--danger, #c0392b); font-size: 12.5px; }
  .progress { height: 8px; border-radius: 4px; background: var(--line); overflow: hidden; margin-bottom: 4px; }
  .progress i { display: block; height: 100%; background: var(--accent); transition: width 0.4s; }
  .link { background: none; border: 0; padding: 0; color: var(--accent); cursor: pointer; font: inherit; min-height: 0; }
  footer { margin-top: 10px; flex-wrap: wrap; }
</style>
