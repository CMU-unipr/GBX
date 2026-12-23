<script lang="ts">
  import { app, openHelp } from '../lib/store.svelte';
  import { GLOSSARY, TOPICS, topic } from '../lib/help';
  import { render } from '../lib/markup';
  import { openLink } from '../lib/update.svelte';

  let q = $state('');
  const current = $derived(app.help.topic ? topic(app.help.topic) : null);
  const groups = ['Start', 'Genome', 'RNA-seq', 'Statistics', 'Tools'] as const;
  const matches = $derived.by(() => {
    const s = q.trim().toLowerCase();
    if (!s) return TOPICS;
    return TOPICS.filter((t) => (t.title + ' ' + t.summary + ' ' + t.sections.map((x) => x.body).join(' ')).toLowerCase().includes(s));
  });
  const gloss = $derived([...GLOSSARY].sort((a, b) => a[0].localeCompare(b[0], 'en', { sensitivity: 'base' })).filter(([k, v]) => !q.trim() || (k + v).toLowerCase().includes(q.trim().toLowerCase())));
  let body: HTMLElement;

  function onClick(e: MouseEvent) {
    const ext = (e.target as HTMLElement).closest('a[data-url]') as HTMLElement | null;
    if (ext) {
      e.preventDefault();
      void openLink(ext.dataset.url!);
      return;
    }
    const a = (e.target as HTMLElement).closest('a[data-topic]') as HTMLElement | null;
    if (a) {
      e.preventDefault();
      openHelp(a.dataset.topic!);
      body?.scrollTo({ top: 0 });
    }
  }
</script>

<aside class="guide" aria-label="Guide">
  <header>
    <strong>Guide</strong>
    <input type="search" placeholder="Search the guide" bind:value={q} aria-label="Search the guide" />
    <button class="icon" onclick={() => (app.help.open = false)} aria-label="Close the guide">×</button>
  </header>
  <div class="cols">
    <nav aria-label="Topics">
      {#each groups as g (g)}
        {@const list = matches.filter((t) => t.group === g)}
        {#if list.length}
          <h4>{g}</h4>
          {#each list as t (t.id)}
            <button class:on={current?.id === t.id} onclick={() => openHelp(t.id)}>{t.title}</button>
          {/each}
        {/if}
      {/each}
      <h4>Reference</h4>
      <button class:on={app.help.topic === 'glossary'} onclick={() => openHelp('glossary')}>Glossary</button>
    </nav>
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <article bind:this={body} onclick={onClick}>
      {#if app.help.topic === 'glossary'}
        <h2>Glossary</h2>
        <dl>
          {#each gloss as [k, v] (k)}<dt>{k}</dt><dd>{v}</dd>{/each}
        </dl>
      {:else if current}
        <h2>{current.title}</h2>
        <p class="summary">{current.summary}</p>
        {#if current.id === 'getting-started' && app.genome}<p><button class="primary" onclick={() => { app.help.open = false; app.tour = true; }}>Take the one-minute guided tour</button></p>{/if}
        {#each current.sections as s (s.heading)}
          <h3>{s.heading}</h3>
          {@html render(s.body)}
        {/each}
      {/if}
    </article>
  </div>
</aside>

<style>
  .guide {
    position: fixed;
    top: 54px;
    right: 0;
    bottom: 28px;
    width: min(760px, calc(100 * var(--vw, 1vw)));
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border-left: 1px solid var(--line);
    box-shadow: -14px 0 40px rgb(10 20 30 / 0.18);
    z-index: 60;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border-bottom: 1px solid var(--line);
  }
  header strong {
    font-size: 15px;
  }
  header input {
    flex: 1;
  }
  .cols {
    display: grid;
    grid-template-columns: 220px minmax(0, 1fr);
    min-height: 0;
    flex: 1;
  }
  nav {
    overflow-y: auto;
    padding: 8px;
    border-right: 1px solid var(--line);
    background: var(--panel);
  }
  nav h4 {
    margin: 12px 6px 4px;
    font-size: 11.5px;
    color: var(--ink-muted);
    font-weight: 700;
  }
  nav button {
    display: block;
    width: 100%;
    height: auto;
    text-align: left;
    border: none;
    background: none;
    padding: 6px 8px;
    border-radius: 6px;
    font-size: 13px;
    white-space: normal;
    line-height: 1.3;
  }
  nav button.on {
    background: var(--selected-bg);
    font-weight: 700;
  }
  article {
    overflow-y: auto;
    padding: 18px 26px 40px;
    font-size: 14px;
    line-height: 1.6;
  }
  article :global(h2) {
    margin: 0 0 6px;
    font-size: 22px;
  }
  .summary {
    font-size: 15px;
    color: var(--ink);
    background: var(--selected-bg);
    padding: 10px 12px;
    border-radius: 8px;
    margin: 6px 0 14px;
  }
  article :global(h3) {
    font-size: 15px;
    margin: 20px 0 6px;
  }
  article :global(p) {
    margin: 0 0 10px;
    max-width: 70ch;
  }
  article :global(ul),
  article :global(ol) {
    margin: 0 0 10px;
    padding-left: 22px;
    max-width: 70ch;
  }
  article :global(li) {
    margin-bottom: 4px;
  }
  article :global(code) {
    font-family: var(--mono);
    font-size: 12.5px;
    background: var(--panel);
    padding: 1px 4px;
    border-radius: 4px;
  }
  article :global(a) {
    color: var(--accent);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 6px 16px;
  }
  dt {
    font-weight: 700;
  }
  dd {
    margin: 0;
  }
</style>
