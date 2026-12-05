<script lang="ts">
  import HelpButton from './HelpButton.svelte';
  import { app, notify } from '../lib/store.svelte';
  import { rna, type ReferenceAudit } from '../lib/samples.svelte';
  import { saveText } from '../lib/api';
  import { num } from '../lib/format';

  let sampleId = $state<number | null>(null);
  let issuesOnly = $state(false);
  let page = $state(0);
  const size = 40;
  const samples = $derived(rna.samples);
  const sample = $derived(samples.find((item) => item.id === sampleId) ?? samples[0]);
  const rows = $derived(sample?.referenceAudit ?? []);
  const labels: Record<ReferenceAudit['status'], string> = {
    exact: 'Exact: name and length match',
    unversioned: 'Unversioned: accession without version, same length',
    unmatched: 'Unmatched: no contig with this name',
    ambiguous: 'Ambiguous: the name fits several contigs',
    length_mismatch: 'Length mismatch: probably another assembly',
    duplicate_mapping: 'Duplicate: two BAM sequences on one contig',
  };
  const accepted = (row: ReferenceAudit) => row.status === 'exact' || row.status === 'unversioned';
  const visible = $derived(issuesOnly ? rows.filter((row) => row.status !== 'exact') : rows);
  const last = $derived(Math.max(0, Math.ceil(visible.length / size) - 1));
  const active = $derived(Math.min(page, last));

  async function exportAudit() {
    const clean = (x: string | number | null) => String(x ?? '').replace(/[\t\r\n]/g, ' ');
    const data = samples.flatMap((s) => (s.referenceAudit ?? []).map((r) =>
      [s.name, s.path, r.reference, r.length, r.contig, r.contigLength, r.status].map(clean).join('\t')));
    try {
      await saveText('GBX_BAM_reference_audit.tsv', ['sample\tpath\tbam_reference\tbam_length\tassembly_contig\tassembly_length\tstatus', ...data].join('\n') + '\n', 'tsv', 'TSV');
    } catch (e) {
      notify(`Cannot save the reference audit: ${e instanceof Error ? e.message : String(e)}`, 'error');
    }
  }
</script>

{#if samples.length}
  <details class="audit">
    <summary>BAM reference audit{#if samples.some((s) => s.unmatchedReferences.length)} · excluded references{/if} <HelpButton id="reference-audit" /></summary>
    <p>Compatibility is checked using names or accessions and lengths. It does not confirm sequence identity by checksum.</p>
    <div class="controls">
      <select aria-label="Sample for BAM reference audit" value={sample?.id} onchange={(e) => { sampleId = Number(e.currentTarget.value); page = 0; }}>
        {#each samples as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
      </select>
      <label><input type="checkbox" bind:checked={issuesOnly} onchange={() => (page = 0)} /> Aliases and exclusions only</label>
      <button onclick={exportAudit} disabled={!samples.some((s) => s.referenceAudit?.length)}>Export all samples</button>
    </div>
    {#if sample}
      <p>{num(sample.matchedRecords)} of {num(app.genome?.records.length ?? 0)} assembly contigs mapped · {num(sample.unmatchedReferences.length)} BAM references excluded</p>
    {/if}
    {#if visible.length}
      <div class="reference-table">
        <table>
          <thead><tr><th>BAM reference</th><th>BAM bp</th><th>Assembly contig</th><th>Assembly bp</th><th>Outcome</th></tr></thead>
          <tbody>
            {#each visible.slice(active * size, (active + 1) * size) as row}
              <tr><td>{row.reference}</td><td>{num(row.length)}</td><td>{row.contig ?? '—'}</td><td>{row.contigLength === null ? '—' : num(row.contigLength)}</td>
                <td>{labels[row.status]}{accepted(row) ? '' : ' · excluded'}</td></tr>
            {/each}
          </tbody>
        </table>
      </div>
      {#if last > 0}
        <div class="controls">
          <button onclick={() => (page = active - 1)} disabled={active === 0}>Previous</button>
          <span>Page {active + 1} of {last + 1}</span>
          <button onclick={() => (page = active + 1)} disabled={active === last}>Next</button>
        </div>
      {/if}
    {:else if rows.length}<p>All BAM references used exact names or accessions and matched lengths.</p>
    {:else}<p>Detailed reference entries are unavailable for this sample.</p>{/if}
  </details>
{/if}

<style>
  .audit { padding: 8px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel); }
  summary { cursor: pointer; font-weight: 700; }
  p { color: var(--ink-muted); margin: 6px 0; }
  .controls, label { display: flex; flex-wrap: wrap; align-items: center; gap: 7px; }
  .reference-table { overflow-x: auto; margin-block: 6px; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: 5px 7px; text-align: left; border-bottom: 1px solid var(--line); }
</style>
