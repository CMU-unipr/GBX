<script lang="ts">
  import { isDesktop } from '../lib/api';
  import { num } from '../lib/format';
  import {
    rna,
    addBams,
    chooseBams,
    conditionColor,
    conditions,
    libIndex,
    libraryOf,
    loadCounts,
    removeSample,
    rescan,
    type Sample,
  } from '../lib/samples.svelte';

  let pathInput = $state('');
  let mapq = $state(rna.minMapq);
  let multi = $state(rna.countMultimapping);
  const changed = $derived(mapq !== rna.minMapq || multi !== rna.countMultimapping);

  const detected = $derived.by(() => {
    const libs = new Set(rna.samples.filter((s) => s.result).map((s) => s.result!.inferredLibrary));
    return libs.size === 1 ? [...libs][0] : libs.size > 1 ? 'misto' : null;
  });

  const LIB_LABEL: Record<string, string> = {
    unstranded: 'non stranded',
    forward: 'stranded diretta',
    reverse: 'stranded inversa',
    misto: 'diverso tra i campioni',
  };

  function pct(a: number, b: number) {
    return b ? `${((a / b) * 100).toLocaleString('it-IT', { maximumFractionDigits: 1 })}%` : '—';
  }

  function qc(s: Sample) {
    const r = s.result!;
    const st = r.stats[libIndex(libraryOf(s))];
    const rrna = r.byKind.find(([k]) => k === 'rRNA')?.[1] ?? 0;
    return { st, rrna, frag: r.fragments };
  }

  async function addFromInput() {
    const paths = pathInput
      .split(/\n|;/)
      .map((p) => p.trim())
      .filter(Boolean);
    if (!paths.length) return;
    pathInput = '';
    await addBams(paths);
  }

  async function onAdd() {
    if (!(await chooseBams())) document.getElementById('bam-path')?.focus();
  }

  function setLibrary(v: string) {
    rna.library = v as typeof rna.library;
    rna.version++;
    loadCounts();
  }

  async function apply() {
    rna.minMapq = mapq;
    rna.countMultimapping = multi;
    await rescan();
  }
</script>

<section class="samples" aria-label="Campioni RNA-seq">
  <div class="add">
    <button class="primary" onclick={onAdd}>Aggiungi BAM</button>
    {#if !isDesktop}
      <div class="pathrow">
        <input
          id="bam-path"
          type="text"
          placeholder="Percorso del file .bam"
          bind:value={pathInput}
          onkeydown={(e) => e.key === 'Enter' && addFromInput()}
          aria-label="Percorso del file BAM"
        />
        <button onclick={addFromInput} disabled={!pathInput.trim()}>Aggiungi</button>
      </div>
    {/if}
    <p class="hint">Serve l'indice accanto al BAM (.bai o .csi). Le sequenze del BAM vengono associate al genoma per nome.</p>
  </div>

  {#if rna.samples.length}
    <ul>
      {#each rna.samples as s (s.id)}
        <li class:expanded={rna.expanded === s.id}>
          <div class="row1">
            <span class="dot" style:background={conditionColor(s.condition)}></span>
            <input class="name" bind:value={s.name} aria-label="Nome del campione" />
            <button class="icon x" onclick={() => removeSample(s.id)} aria-label="Rimuovi {s.name}" title="Rimuovi">×</button>
          </div>
          <div class="row2">
            <label>
              Condizione
              <input class="cond" bind:value={s.condition} list="cond-list" onchange={() => rna.version++} />
            </label>
            <button
              class="reads"
              class:on={rna.expanded === s.id}
              onclick={() => (rna.expanded = rna.expanded === s.id ? null : s.id)}
              disabled={s.status !== 'done'}
              title="Mostra le singole read nella vista (fino a 50 kb)"
            >
              Read
            </button>
          </div>
          {#if s.status === 'running'}
            <div class="progress" aria-label="Analisi in corso"><span style:width="{Math.max(3, s.progress * 100)}%"></span></div>
            <p class="meta">Analisi del BAM… {Math.round(s.progress * 100)}%</p>
          {:else if s.status === 'failed'}
            <p class="meta err">{s.error}</p>
          {:else if s.result}
            {@const q = qc(s)}
            <p class="meta">
              {num(q.frag)} {s.result.paired ? 'coppie' : 'read'} · {LIB_LABEL[libraryOf(s)]}
            </p>
            <p class="meta">
              Assegnate {pct(q.st.assigned, q.frag)}, ambigue {pct(q.st.ambiguous, q.frag)}, di cui rRNA {pct(q.rrna, q.st.assigned)}
            </p>
          {/if}
        </li>
      {/each}
    </ul>
    <datalist id="cond-list">
      {#each conditions() as c (c)}<option value={c}></option>{/each}
    </datalist>

    <fieldset>
      <legend>Tipo di libreria</legend>
      <select value={rna.library} onchange={(e) => setLibrary((e.target as HTMLSelectElement).value)}>
        <option value="auto">Automatico{detected ? ` (rilevato: ${LIB_LABEL[detected]})` : ''}</option>
        <option value="unstranded">Non stranded</option>
        <option value="forward">Stranded diretta (read 1 sul filamento del gene)</option>
        <option value="reverse">Stranded inversa (dUTP, TruSeq)</option>
      </select>
      <label class="check">
        <input type="checkbox" bind:checked={rna.normalize} onchange={() => rna.version++} />
        Copertura normalizzata per profondità (per milione di read)
      </label>
      <label class="check">
        <input type="checkbox" checked={rna.scale === 'log'} onchange={(e) => (rna.scale = (e.target as HTMLInputElement).checked ? 'log' : 'linear')} />
        Scala logaritmica della copertura
      </label>
    </fieldset>

    <fieldset>
      <legend>Filtri dei conteggi</legend>
      <label class="inline">
        MAPQ minimo
        <input type="number" min="0" max="60" bind:value={mapq} />
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={multi} />
        Conta anche le read multi-mapping (NH &gt; 1)
      </label>
      <button onclick={apply} disabled={!changed}>Applica e rianalizza</button>
      <p class="hint">Le regole seguono featureCounts: una read conta se si sovrappone a un solo gene; le coppie paired-end contano una volta.</p>
    </fieldset>
  {:else}
    <p class="empty">Aggiungi uno o più BAM allineati su questo genoma per vedere copertura, read e conteggi per gene. Assegna a ogni campione la sua condizione per confrontarle.</p>
  {/if}
</section>

<style>
  .samples {
    padding: 10px 10px 16px;
    overflow-x: hidden;
    overflow-y: auto;
    flex: 1;
    min-height: 0;
  }
  .add {
    display: grid;
    gap: 8px;
  }
  .pathrow {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 6px;
  }
  .pathrow input {
    width: 100%;
    min-width: 0;
  }
  .hint,
  .empty {
    font-size: 12px;
    color: var(--ink-muted);
    line-height: 1.45;
    margin: 2px 0 0;
  }
  .empty {
    margin-top: 14px;
  }
  ul {
    list-style: none;
    padding: 0;
    margin: 12px 0 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
  }
  li {
    min-width: 0;
    overflow: hidden;
    padding: 8px 8px 9px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--line);
  }
  li.expanded {
    border-color: var(--accent);
  }
  .row1,
  .row2 {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .row2 {
    margin-top: 6px;
  }
  .dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex: none;
  }
  .name {
    flex: 1;
    width: 100%;
    min-width: 0;
    height: 26px;
    border-color: transparent;
    background: transparent;
    font-weight: 700;
    padding: 0 4px;
  }
  .name:hover,
  .name:focus {
    border-color: var(--line);
    background: var(--surface);
  }
  .x {
    width: 24px;
    height: 24px;
    border: none;
    color: var(--ink-muted);
  }
  .row2 label {
    display: flex;
    overflow: hidden;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--ink-muted);
    flex: 1;
    min-width: 0;
  }
  .cond {
    flex: 1;
    width: 100%;
    min-width: 0;
    height: 26px;
    font-size: 12.5px;
  }
  .reads {
    height: 26px;
    font-size: 12px;
    padding: 0 8px;
  }
  .reads.on {
    background: var(--selected-bg);
    border-color: var(--accent);
  }
  .progress {
    height: 4px;
    border-radius: 2px;
    background: var(--line);
    margin-top: 8px;
    overflow: hidden;
  }
  .progress span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .meta {
    overflow-wrap: anywhere;
    margin: 5px 0 0;
    font-size: 11.5px;
    color: var(--ink-muted);
    font-variant-numeric: tabular-nums;
  }
  .meta.err {
    color: var(--stop);
  }
  fieldset {
    border: none;
    padding: 0;
    margin: 16px 0 0;
    display: grid;
    gap: 8px;
  }
  legend {
    font-weight: 700;
    font-size: 12.5px;
    margin-bottom: 6px;
    padding: 0;
  }
  .check {
    display: flex;
    align-items: flex-start;
    gap: 7px;
    font-size: 12.5px;
    line-height: 1.35;
  }
  .check input {
    margin-top: 1px;
  }
  .inline {
    display: flex;
    align-items: center;
    justify-content: space-between;
    font-size: 12.5px;
  }
  .inline input {
    width: 70px;
    height: 28px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface);
  }
  select {
    width: 100%;
  }
</style>
