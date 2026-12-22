<script lang="ts">
  // From a gene to NCBI BLAST and to the protein domains of InterPro / Pfam.
  import type { FeatureDetail } from '../lib/types';
  import { PROGRAMS, openBlast, domains, domainKey, domainUrl, lookupDomains, scanDomains, savedEmail, seqName } from '../lib/online.svelte';
  import { openLink } from '../lib/update.svelte';
  import { searchSimilar } from '../lib/homology.svelte';
  import { num } from '../lib/format';
  import HelpButton from './HelpButton.svelte';
  let { d }: { d: FeatureDetail } = $props();
  const programs = $derived(PROGRAMS.filter((p) => (p.uses === 'protein' ? !!d.protein : !!d.nucleotides && !d.nucleotidesTruncated)));
  const key = $derived(d.protein ? domainKey(d.protein) : '');
  const r = $derived(domains.by[key]);
  let all = $state(false);
  let email = $state(savedEmail());
  const isMain = (x: { database: string }) => /^pfam$/i.test(x.database);
  const hasPfam = $derived(!!r?.domains.some(isMain));
  const shown = $derived((r?.domains ?? []).filter((x) => all || !hasPfam || isMain(x)));
  const W = 300;
  const COLORS = ['#0E7C7B', '#D9822B', '#7C5CC4', '#C2417A', '#5E8C31', '#3A6EA5'];
  const color = (acc: string) => COLORS[[...new Set(shown.map((x) => x.accession))].indexOf(acc) % COLORS.length];
</script>

{#if programs.length}
<section class="online">
  <h3>Search this gene <HelpButton id="online-search" /></h3>
  <p class="row"><b>Open genomes:</b>
    {#if d.protein}<button onclick={() => searchSimilar([d.feature.id], 'protein', d.feature.name)}>Protein</button>{/if}
    <button onclick={() => searchSimilar([d.feature.id], 'dna', d.feature.name)}>DNA</button>
  </p>
  <p class="row"><b>NCBI:</b>
    {#each programs as p (p.id)}<button onclick={() => openBlast(p.id, seqName(d), p.uses === 'protein' ? d.protein.replace(/\*+$/, '') : d.nucleotides)} title="{p.label}: opens NCBI BLAST in your browser with this sequence">{p.id}</button>{/each}
  </p>
  {#if d.protein}
    <p class="row"><b>Domains:</b>
      <button onclick={() => lookupDomains(d.protein)} disabled={r?.status === 'busy' || r?.status === 'done'} title="Protein domains from InterPro (Pfam, CDD, PROSITE and others)">InterPro and Pfam</button>
    </p>
    {#if r?.status === 'busy'}<p class="msg" role="status">{r.message}</p>{/if}
    {#if r?.status === 'error'}<p class="msg err">{r.message} <button class="link" onclick={() => { delete domains.by[key]; void lookupDomains(d.protein); }}>Try again</button></p>{/if}
    {#if r?.status === 'unknown'}
      <p class="msg">{r.message} A new scan sends this protein and your e-mail address to EMBL-EBI and takes some minutes.</p>
      <form onsubmit={(e) => { e.preventDefault(); void scanDomains(d.protein, email.trim(), seqName(d)); }}>
        <input type="email" bind:value={email} placeholder="your e-mail" aria-label="E-mail address for EMBL-EBI" />
        <button type="submit">Run InterProScan</button>
      </form>
    {/if}
    {#if r?.status === 'done'}
      {#if !r.domains.length}<p class="msg">No known domain in this protein.</p>
      {:else}
        <svg viewBox="0 0 {W} {16 + shown.length * 9}" role="img" aria-label="Position of the domains on the protein">
          <line x1="0" x2={W} y1="5" y2="5" stroke="currentColor" stroke-width="2" opacity="0.5" />
          {#each shown as x, i (i)}
            <rect x={((x.start - 1) / r.length) * W} y={12 + i * 9} width={Math.max(2, ((x.end - x.start + 1) / r.length) * W)} height="6" rx="2" fill={color(x.accession)}><title>{x.name}: {x.start}–{x.end}</title></rect>
          {/each}
        </svg>
        <ul>
          {#each shown as x, i (i)}
            <li><i style:background={color(x.accession)}></i><button class="link" onclick={() => openLink(domainUrl(x))} title="Open its page in the browser">{x.accession}</button> {x.name} <span class="dim">{x.database} · {num(x.start)}–{num(x.end)}{x.evalue !== null ? ` · E ${x.evalue.toExponential(0)}` : ''}</span></li>
          {/each}
        </ul>
        {#if hasPfam && r.domains.length > shown.length || all}<button class="link" onclick={() => (all = !all)}>{all ? 'Only Pfam' : `All databases (${r.domains.length})`}</button>{/if}
      {/if}
    {/if}
  {/if}
</section>
{/if}

<style>
  .online { margin-top: 16px; }
  h3 { font-size: 13px; margin: 0 0 6px; }
  .row { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; margin: 0 0 6px; font-size: 12.5px; }
  .row b { font-weight: 600; min-width: 92px; }
  .row button { height: 26px; font-size: 12px; padding: 0 8px; }
  .msg { font-size: 12px; margin: 4px 0; line-height: 1.45; }
  .err { color: var(--stop); }
  form { display: flex; gap: 6px; }
  form input { flex: 1; min-width: 0; height: 28px; padding: 0 7px; border: 1px solid var(--line); border-radius: 6px; background: var(--surface); color: var(--ink); }
  svg { width: 100%; display: block; }
  ul { list-style: none; margin: 4px 0; padding: 0; font-size: 12px; line-height: 1.5; }
  li i { display: inline-block; width: 8px; height: 8px; border-radius: 2px; margin-right: 5px; }
  .dim { color: var(--ink-muted); }
  .link { height: auto; border: none; background: none; padding: 0; color: var(--accent); font-size: inherit; }
</style>
