// Multiple selection of features (genes, CDS, RNAs) shared by the gene list,
// the genome view and the right-click menu; FASTA export of the selection.
import { call, copyText, saveText, isDesktop } from './api';
import { app, notify } from './store.svelte';
import { num } from './format';

export const picks = $state({
  ids: [] as number[],
  /** last row clicked without Shift: start of a Shift+click range */
  anchor: null as number | null,
});

const isMac = typeof navigator !== 'undefined' && /Mac|iPhone|iPad/.test(navigator.platform);
/** the "add to selection" modifier: ⌘ on macOS (where Ctrl-click is a right-click), Ctrl elsewhere */
export const addKey = (e: MouseEvent | KeyboardEvent) => (isMac ? e.metaKey : e.ctrlKey || e.metaKey);

export function setPicks(ids: number[], anchor: number | null = ids[ids.length - 1] ?? null) {
  picks.ids = [...new Set(ids)];
  picks.anchor = anchor;
}

export function togglePick(id: number) {
  picks.ids = picks.ids.includes(id) ? picks.ids.filter((x) => x !== id) : [...picks.ids, id];
  picks.anchor = id;
}

export function clearPicks() {
  picks.ids = [];
  picks.anchor = null;
}

/** set by the gene list while it is shown: "Select all listed features" in the menu */
export const listHooks: { selectAll: null | (() => void) } = { selectAll: null };

export function isPicked(id: number) {
  return picks.ids.includes(id);
}

type FastaResult = { fasta: string; count: number; skipped: string[] };

async function fasta(ids: number[], molecule: 'dna' | 'protein'): Promise<FastaResult | null> {
  const g = app.genome;
  if (!g || !ids.length) return null;
  return call<FastaResult>('features_fasta', { genomeId: g.id, ids, molecule });
}

function skippedNote(r: FastaResult, molecule: 'dna' | 'protein') {
  if (!r.skipped.length) return '';
  const why = molecule === 'protein' ? 'not protein-coding' : 'no DNA sequence in the file';
  return `; ${r.skipped.length} skipped (${why}: ${r.skipped.slice(0, 3).join(', ')}${r.skipped.length > 3 ? '…' : ''})`;
}

/** Save the features as a multi-FASTA file (nucleotides or proteins). */
export async function saveFasta(ids: number[], molecule: 'dna' | 'protein') {
  try {
    const r = await fasta(ids, molecule);
    if (!r) return;
    if (!r.count) {
      notify(molecule === 'protein' ? 'None of the selected features codes for a protein (only CDS have a protein sequence).' : 'No sequence to save: the file has no DNA sequence.', 'error', 8000);
      return;
    }
    const name = `${baseName()}_${r.count === 1 ? r.fasta.slice(1).split(/\s/)[0] : `${r.count}_genes`}_${molecule === 'protein' ? 'protein.faa' : 'dna.fna'}`;
    if (await saveText(name, r.fasta, molecule === 'protein' ? 'faa' : 'fna', molecule === 'protein' ? 'Protein FASTA' : 'Nucleotide FASTA')) {
      notify(`Saved ${num(r.count)} ${molecule === 'protein' ? 'protein' : 'nucleotide'} ${r.count === 1 ? 'sequence' : 'sequences'}${skippedNote(r, molecule)}`);
    }
  } catch (e) {
    notify(`Cannot create the FASTA file: ${e instanceof Error ? e.message : e}`, 'error');
  }
}

/** Copy the features as FASTA text to the clipboard. */
export async function copyFasta(ids: number[], molecule: 'dna' | 'protein') {
  try {
    const r = await fasta(ids, molecule);
    if (!r) return;
    if (!r.count) {
      notify(molecule === 'protein' ? 'None of the selected features codes for a protein.' : 'No sequence to copy.', 'error');
      return;
    }
    await copyText(r.fasta);
    notify(`Copied ${num(r.count)} ${molecule === 'protein' ? 'protein' : 'nucleotide'} ${r.count === 1 ? 'sequence' : 'sequences'} (FASTA)${skippedNote(r, molecule)}`);
  } catch (e) {
    notify(`Cannot copy: ${e instanceof Error ? e.message : e}`, 'error');
  }
}

const baseName = () => (app.genome?.name ?? 'genes').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');

/** Save a table of the features (annotation and sequences) as Excel or CSV. */
export async function saveTable(ids: number[], format: 'xlsx' | 'csv' = 'xlsx') {
  const g = app.genome;
  if (!g || !ids.length) return;
  const name = `${baseName()}_${ids.length}_genes.${format}`;
  try {
    let n = 0;
    if (isDesktop) {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({ defaultPath: name, filters: [{ name: format === 'xlsx' ? 'Excel workbook' : 'CSV table', extensions: [format] }] });
      if (!path) return;
      n = (await call<{ count: number }>('features_table', { genomeId: g.id, ids, format, path })).count;
    } else {
      const r = await call<{ count: number; base64: string }>('features_table', { genomeId: g.id, ids, format });
      n = r.count;
      const bytes = Uint8Array.from(atob(r.base64), (c) => c.charCodeAt(0));
      const type = format === 'xlsx' ? 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' : 'text/csv';
      const url = URL.createObjectURL(new Blob([bytes], { type }));
      const a = document.createElement('a');
      a.href = url;
      a.download = name;
      a.click();
      setTimeout(() => URL.revokeObjectURL(url), 1000);
    }
    notify(`Saved a table of ${num(n)} ${n === 1 ? 'feature' : 'features'} (${format === 'xlsx' ? 'Excel' : 'CSV'}): locus tag, gene, product, position, length, DNA and protein sequence`);
  } catch (e) {
    notify(`Cannot save the table: ${e instanceof Error ? e.message : e}`, 'error');
  }
}

/** Dialogs that act on several genes: batch qPCR primers, similarity search. */
export const geneTools = $state({ primers: [] as number[], similar: [] as number[] });

/** Right-click menu: acts on the selection, or only on the clicked feature when it is not selected. */
export const featureMenu = $state({ open: false, x: 0, y: 0, source: 'view' as 'view' | 'list', ids: [] as number[] });

export function openFeatureMenu(e: MouseEvent, id: number, source: 'view' | 'list') {
  e.preventDefault();
  featureMenu.ids = picks.ids.includes(id) ? [...picks.ids] : [id];
  featureMenu.x = e.clientX;
  featureMenu.y = e.clientY;
  featureMenu.source = source;
  featureMenu.open = true;
}
