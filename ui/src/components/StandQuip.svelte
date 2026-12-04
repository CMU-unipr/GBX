<script lang="ts">
  // One optional line of Manga-mode banter; renders nothing in Classic or with banter off.
  import { app } from '../lib/store.svelte';
  import { standLine } from '../lib/stand-copy';
  let { line }: { line: Parameters<typeof standLine>[1] } = $props();
</script>

{#if app.settings.appearance === 'manga' && app.settings.standBanter}
  <span class="quip">{standLine(app.settings.standLanguage, line)}</span>
{/if}

<style>
  .quip {
    display: block;
    flex-basis: 100%;
    font-style: italic;
    color: var(--ink-muted);
    font-size: 12.5px;
  }
</style>
