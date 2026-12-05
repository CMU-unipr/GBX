<script lang="ts">
  import { standLine } from '../lib/stand-copy';
  import type { Snippet } from 'svelte';
  import { app } from '../lib/store.svelte';
  import { mangaArt } from '../lib/manga-art';
  import DetectiveBacterium from './DetectiveBacterium.svelte';

  let { panel, title, description, actions }: {
    panel: 'qc' | 'regulation' | 'variants';
    title: string;
    description: string;
    actions?: Snippet;
  } = $props();

  const art = {
    qc: { url: mangaArt('qc'), text: 'Koichi Hirose and Echoes ACT 3', pose: 'listen' as const },
    regulation: { url: mangaArt('regulation'), text: 'Rohan Kishibe and Heaven’s Door', pose: 'read' as const },
    variants: { url: mangaArt('variants'), text: 'Josuke Higashikata and Crazy Diamond', pose: 'fix' as const },
  };
  const showArt = $derived(app.settings.appearance === 'manga' && app.settings.showArtwork);
</script>

<div class="panel-empty" class:illustrated={showArt}>
  <div class="copy">
    <h3>{title}</h3>
    <p>{description}</p>
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
  {#if showArt}
    <figure>
      {#if art[panel].url}<img src={art[panel].url} alt="" width="860" height="573" loading="lazy" decoding="async" />{:else}<DetectiveBacterium pose={art[panel].pose} />{/if}
      <figcaption>{art[panel].url ? art[panel].text : 'The GBX detective bacterium'}{#if app.settings.standBanter}<span>{standLine(app.settings.standLanguage, panel)}</span>{/if}</figcaption>
    </figure>
  {/if}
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
  .illustrated { grid-template-columns: minmax(0, 1fr) minmax(90px, 30%); }
  .copy { align-self: center; }
  h3 { margin: 0 0 5px; font-size: 15px; }
  p { color: var(--ink-muted); margin: 0; line-height: 1.4; }
  .actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; margin-top: 8px; }
  figure { margin: 0; }
  img { display: block; width: 100%; height: auto; aspect-ratio: 3 / 2; border-radius: 5px; border: 1px solid var(--line); }
  figcaption span { display: block; font-style: italic; }
  figcaption { margin-top: 3px; color: var(--ink-muted); font-size: 11.5px; }
  @media (max-width: 640px) {
    .illustrated { grid-template-columns: minmax(0, 1fr); }
    figure { width: min(100%, 220px); }
  }
  @media (max-height: 660px) {
    .panel-empty { padding: 8px; }
    figure { max-width: 142px; justify-self: end; }
  }
</style>
