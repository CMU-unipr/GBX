<script lang="ts" generics="T extends Command">
  import HelpButton from './HelpButton.svelte';
  import { tick } from 'svelte';
  import { recentCommand, searchCommands, type Command } from '../lib/commands';

  let { commands, onchoose }: { commands: readonly T[]; onchoose: (command: T) => void } = $props();
  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let opener: HTMLElement | null = null;
  let query = $state('');
  let active = $state(0);
  let recent = $state<string[]>([]);
  const items = $derived(searchCommands(commands, query, recent));

  function readRecent() {
    try {
      const saved = JSON.parse(localStorage.getItem('gbx.recentCommands') ?? '[]');
      if (Array.isArray(saved)) recent = saved.filter((value) => typeof value === 'string').slice(0, 5);
    } catch { /* Optional local preference. */ }
  }

  export async function open() {
    if (!dialog || dialog.open) return;
    opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    query = '';
    active = 0;
    readRecent();
    dialog.showModal();
    await tick();
    input?.focus();
  }

  export function isOpen() {
    return Boolean(dialog?.open);
  }

  function choose(command: T) {
    recent = recentCommand(recent, command.id);
    try { localStorage.setItem('gbx.recentCommands', JSON.stringify(recent)); } catch { /* Optional local preference. */ }
    dialog.close();
    onchoose(command);
  }

  async function onKey(event: KeyboardEvent) {
    if (event.isComposing) return;
    if (event.key === 'Enter' && items[active]) {
      event.preventDefault();
      choose(items[active]);
    } else if (event.key === 'Escape') {
      event.preventDefault();
      dialog.close();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      active = Math.max(0, Math.min(items.length - 1, active + (event.key === 'ArrowDown' ? 1 : -1)));
      await tick();
      dialog.querySelector('[data-current="true"]')?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

<dialog bind:this={dialog} onclose={() => opener?.focus()} aria-labelledby="gbx-command-title">
  <header>
    <h2 id="gbx-command-title">Find an analysis <HelpButton id="shortcuts" /></h2>
    <button class="icon" onclick={() => dialog.close()} aria-label="Close analyses">×</button>
  </header>
  <input type="search" bind:this={input} bind:value={query} aria-label="Filter analyses" placeholder="Search analyses and actions" aria-describedby="gbx-command-hint"
    oninput={() => (active = 0)} onkeydown={onKey} />
  <p id="gbx-command-hint" class="hint">Type what you want to do, in English or Italian (e.g. qualità, volcano, primer) · ↑ ↓ choose · Enter open · Esc close{#if !query.trim() && recent.length} · recent actions first{/if}</p>
  <span class="sr-only" aria-live="polite">{items[active]?.label ?? 'No matching action'}</span>
  <ul>
    {#each items as item, i (item.id)}
      <li><button data-current={i === active} onclick={() => choose(item)}><strong>{item.label}</strong><span>{item.desc}</span></button></li>
    {:else}
      <li class="none" role="status">No analyses match your search.</li>
    {/each}
  </ul>
</dialog>

<style>
  dialog {
    color: var(--ink);
    background: var(--surface);
    width: min(540px, calc(calc(100 * var(--vw, 1vw)) - 28px));
    max-height: min(590px, calc(calc(100 * var(--vh, 1vh)) - 28px));
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 16px 54px rgb(22 11 25 / 0.3);
  }
  dialog::backdrop { background: rgb(26 15 33 / 0.46); }
  header { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 8px; }
  h2 { font-size: 15px; margin: 0; }
  input { width: 100%; }
  .hint { margin: 4px 0 0; color: var(--ink-muted); font-size: 12px; }
  .sr-only { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  ul { max-height: min(420px, calc(58 * var(--vh, 1vh))); overflow: auto; margin: 8px 0 0; padding: 0; list-style: none; }
  li button {
    display: grid;
    gap: 3px;
    width: 100%;
    height: auto;
    min-height: 41px;
    padding: 7px;
    border-color: transparent;
    text-align: left;
    white-space: normal;
  }
  li button[data-current='true'] { background: var(--selected-bg); border-color: var(--accent); }
  span, .none { color: var(--ink-muted); font-size: 12px; }
  .none { padding: 10px 6px; }
</style>
