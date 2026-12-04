<script lang="ts">
  import { openHelp } from '../lib/store.svelte';
  import { topic } from '../lib/help';

  let { id, label = '' }: { id: string; label?: string } = $props();
  const t = $derived(topic(id));
</script>

<button
  class="help"
  class:withlabel={!!label}
  onclick={(e) => {
    e.stopPropagation();
    openHelp(id);
  }}
  title={t ? `${t.title}: ${t.summary}` : 'Help'}
  aria-label={`Help: ${t?.title ?? id}`}
>
  <span class="q" aria-hidden="true">?</span>{#if label}<span>{label}</span>{/if}
</button>

<style>
  .help {
    height: 20px;
    min-width: 20px;
    padding: 0;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--ink-muted);
    font-size: 11.5px;
    font-weight: 700;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    vertical-align: middle;
    flex: none;
  }
  .help.withlabel {
    padding: 0 8px 0 3px;
    font-weight: 600;
  }
  .help:hover:not(:disabled) {
    color: var(--accent);
    border-color: var(--accent);
    background: var(--surface);
  }
  .q {
    width: 14px;
    height: 14px;
    line-height: 14px;
    border-radius: 7px;
    text-align: center;
  }
  .withlabel .q {
    background: var(--accent);
    color: var(--accent-ink);
  }
</style>
