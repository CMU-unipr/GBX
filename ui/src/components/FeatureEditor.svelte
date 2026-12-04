<script lang="ts">
  // Form to add a feature (from a selected region) or change an existing one.
  import { app } from '../lib/store.svelte';
  import { addFeature, deleteFeature, updateFeature, EDIT_KINDS } from '../lib/edit';
  import HelpButton from './HelpButton.svelte';

  let {
    mode,
    featureId = null,
    record,
    start,
    end,
    strand = 1,
    kind = 'CDS',
    qualifiers = [],
    regClass = '',
    onclose,
  }: {
    mode: 'add' | 'edit';
    featureId?: number | null;
    record: number;
    start: number;
    end: number;
    strand?: number;
    kind?: string;
    qualifiers?: [string, string][];
    regClass?: string;
    onclose: () => void;
  } = $props();

  // the form edits copies of the values it was opened with
  // svelte-ignore state_referenced_locally
  let f = $state({ kind, start: start + 1, end, strand, quals: (qualifiers.length ? qualifiers.filter(([k]) => k !== 'translation') : regClass ? [['regulatory_class', regClass], ['note', ''], ['inference', 'predicted by GBX']] : [['locus_tag', ''], ['product', ''], ['note', '']]).map(([k, v]) => ({ k, v })) });
  let busy = $state(false);
  let confirmDelete = $state(false);
  const recLen = $derived(app.genome?.records[record]?.length ?? 0);
  const len = $derived(f.end - f.start + 1);
  const problems = $derived.by(() => {
    const p: string[] = [];
    if (!(f.start >= 1 && f.end <= recLen && f.end >= f.start)) p.push(`Start and end must be within 1–${recLen.toLocaleString('en-US')}, start ≤ end.`);
    if (f.kind === 'CDS' && len % 3 !== 0) p.push(`A CDS should be a multiple of 3 bases long (now ${len}).`);
    if (f.quals.some((q) => q.k && !/^[A-Za-z_][A-Za-z0-9_]*$/.test(q.k))) p.push('Qualifier names use letters, digits and _ only.');
    return p;
  });
  const blocking = $derived(problems.length > 0 && !problems.every((x) => x.startsWith('A CDS')));

  async function save() {
    busy = true;
    const quals = f.quals.filter((q) => q.k.trim() && q.v.trim()).map((q) => [q.k.trim(), q.v.trim()] as [string, string]);
    const e = { record, kind: f.kind, start: f.start - 1, end: f.end, strand: f.strand, qualifiers: quals };
    const ok = mode === 'add' ? await addFeature(e) : await updateFeature(featureId!, e);
    busy = false;
    if (ok) onclose();
  }
  async function remove() {
    busy = true;
    const ok = await deleteFeature(featureId!);
    busy = false;
    if (ok) onclose();
  }
</script>

<section class="editor" aria-label={mode === 'add' ? 'Add a feature' : 'Edit the feature'}>
  <h3>{mode === 'add' ? 'Add a feature' : 'Edit the feature'} <HelpButton id="editing" /></h3>
  <div class="grid">
    <label>Type
      <select bind:value={f.kind}>
        {#each EDIT_KINDS.includes(f.kind) ? EDIT_KINDS : [f.kind, ...EDIT_KINDS] as k (k)}<option value={k}>{k}</option>{/each}
      </select>
    </label>
    <label>Strand
      <select bind:value={f.strand}>
        <option value={1}>+ (forward)</option>
        <option value={-1}>− (reverse)</option>
      </select>
    </label>
    <label>Start <input type="number" min="1" max={recLen} bind:value={f.start} /></label>
    <label>End <input type="number" min="1" max={recLen} bind:value={f.end} /></label>
  </div>
  <p class="dim">{app.genome?.records[record]?.name}:{f.start.toLocaleString('en-US')}–{f.end.toLocaleString('en-US')}, {len.toLocaleString('en-US')} bp, positions 1-based as in GenBank{mode === 'edit' ? '. Saving a new range replaces joined (multi-part) locations with a simple one.' : ''}</p>
  <h4>Qualifiers</h4>
  {#each f.quals as q, i (i)}
    <div class="q">
      <input class="k" bind:value={q.k} placeholder="name, e.g. product" list="qual-names" />
      <input class="v" bind:value={q.v} placeholder="value" />
      <button class="icon" onclick={() => f.quals.splice(i, 1)} aria-label="Remove qualifier" title="Remove">×</button>
    </div>
  {/each}
  <datalist id="qual-names">
    {#each ['locus_tag', 'gene', 'product', 'note', 'inference', 'function', 'EC_number', 'protein_id', 'db_xref', 'regulatory_class', 'ncRNA_class', 'experiment', 'pseudo'] as n (n)}<option value={n}></option>{/each}
  </datalist>
  <button class="link" onclick={() => f.quals.push({ k: '', v: '' })}>+ Add qualifier</button>
  {#each problems as p (p)}<p class="warn">{p}</p>{/each}
  <div class="acts">
    <button class="primary" onclick={save} disabled={busy || blocking}>{busy ? 'Saving…' : mode === 'add' ? 'Add feature' : 'Save changes'}</button>
    <button onclick={onclose} disabled={busy}>Cancel</button>
    {#if mode === 'edit'}
      {#if confirmDelete}
        <button class="danger" onclick={remove} disabled={busy}>Delete for good</button>
      {:else}
        <button class="danger-o" onclick={() => (confirmDelete = true)} disabled={busy}>Delete feature</button>
      {/if}
    {/if}
  </div>
  <p class="dim">Changes stay in memory until you choose <b>Save annotation (GenBank)</b> in the Analysis menu; RNA-seq counts are recomputed automatically.</p>
</section>

<style>
  .editor {
    border: 1px solid var(--accent);
    border-radius: 10px;
    padding: 10px 12px;
    margin: 10px 0;
    background: var(--surface);
  }
  h3 {
    margin: 0 0 8px;
    font-size: 14px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  h4 {
    margin: 10px 0 4px;
    font-size: 12.5px;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px 10px;
  }
  .grid label {
    display: grid;
    gap: 3px;
    font-size: 12px;
    color: var(--ink-muted);
  }
  .grid input,
  .grid select {
    width: 100%;
  }
  .q {
    display: grid;
    grid-template-columns: 110px minmax(0, 1fr) 24px;
    gap: 4px;
    margin-bottom: 4px;
  }
  .q input {
    min-width: 0;
  }
  .dim {
    font-size: 11.5px;
    color: var(--ink-muted);
    margin: 6px 0 0;
    line-height: 1.45;
  }
  .warn {
    color: var(--warn, #b26b00);
    font-size: 12px;
    margin: 4px 0 0;
  }
  .acts {
    display: flex;
    gap: 6px;
    margin-top: 10px;
    flex-wrap: wrap;
  }
  .link {
    border: none;
    background: none;
    color: var(--accent);
    padding: 0;
    height: auto;
    font-size: 12.5px;
  }
  .danger {
    background: #c0392b;
    color: #fff;
    border-color: #c0392b;
  }
  .danger-o {
    color: #c0392b;
  }
</style>
