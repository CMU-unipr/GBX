// Tiny renderer for the guide's mini-markup (see help.ts). Input is trusted
// (written in this repository) but is still escaped before formatting.

import { TOPICS } from './help';
import { REFS } from './references';

const titleOf = (id: string) => TOPICS.find((t) => t.id === id)?.title ?? id;

function esc(s: string): string {
  return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
}

function inline(s: string): string {
  return esc(s)
    .replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>')
    .replace(/`(.+?)`/g, '<code>$1</code>')
    .replace(/\{\{([a-z0-9]+)(?:\|(.+?))?\}\}/g, (m, key: string, text?: string) => (REFS[key] ? `<a href="https://doi.org/${REFS[key].doi}" data-url="https://doi.org/${REFS[key].doi}" title="${esc(REFS[key].full)}">${text ?? esc(REFS[key].short)}</a>` : m))
    .replace(/\[\[([a-z0-9-]+)\|(.+?)\]\]/g, '<a href="#" data-topic="$1">$2</a>')
    .replace(/\[\[([a-z0-9-]+)\]\]/g, (_m, id: string) => `<a href="#" data-topic="${id}">${esc(titleOf(id))}</a>`);
}

export function render(text: string): string {
  const out: string[] = [];
  for (const block of text.trim().split(/\n\s*\n/)) {
    const lines = block.split('\n').map((l) => l.trim());
    if (lines.every((l) => l.startsWith('- '))) {
      out.push('<ul>' + lines.map((l) => `<li>${inline(l.slice(2))}</li>`).join('') + '</ul>');
    } else if (lines.every((l) => /^\d+\. /.test(l))) {
      out.push('<ol>' + lines.map((l) => `<li>${inline(l.replace(/^\d+\. /, ''))}</li>`).join('') + '</ol>');
    } else {
      // a paragraph possibly followed by list items
      const para: string[] = [];
      const items: string[] = [];
      for (const l of lines) (l.startsWith('- ') ? items : para).push(l);
      if (para.length) out.push(`<p>${inline(para.join(' '))}</p>`);
      if (items.length) out.push('<ul>' + items.map((l) => `<li>${inline(l.slice(2))}</li>`).join('') + '</ul>');
    }
  }
  return out.join('');
}
