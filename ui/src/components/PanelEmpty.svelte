<script lang="ts">
  import type { Snippet } from 'svelte';
  import { app } from '../lib/store.svelte';

  let { panel, title, description, actions }: {
    panel: 'qc' | 'regulation' | 'variants';
    title: string;
    description: string;
    actions?: Snippet;
  } = $props();

</script>

<div class="panel-empty">
  <div class="copy">
    <h3>{title}</h3>
    <p>{description}</p>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</div>

<style>
  .panel-empty {
    display: grid;
    gap: 12px;
    align-items: start;
    padding: 14px;
    max-width: 760px;
    margin: 0 auto;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--surface);

  }
  .copy { align-self: center; }
  h3 { margin: 0 0 5px; font-size: 15px; }
  p { color: var(--ink-muted); margin: 0; line-height: 1.4; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-top: 8px; }
  @media (max-height: 660px) {
    .panel-empty { padding: 8px; }
  }
</style>
