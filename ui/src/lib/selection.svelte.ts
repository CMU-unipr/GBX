// Multiple selection of features (genes, CDS, RNAs) shared by the gene list,
// the genome view and the right-click menu; FASTA export of the selection.
import { call, copyText, saveText } from './api';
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
    const base = (app.genome?.name ?? 'genes').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
    const name = `${base}_${r.count === 1 ? r.fasta.slice(1).split(/\s/)[0] : `${r.count}_genes`}_${molecule === 'protein' ? 'protein.faa' : 'dna.fna'}`;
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

/** Right-click menu for the picked features. */
export const featureMenu = $state({ open: false, x: 0, y: 0, source: 'view' as 'view' | 'list' });

export function openFeatureMenu(e: MouseEvent, id: number, source: 'view' | 'list') {
  e.preventDefault();
  // right-click on a feature outside the selection: it becomes the selection
  if (!picks.ids.includes(id)) setPicks([id]);
  featureMenu.x = e.clientX;
  featureMenu.y = e.clientY;
  featureMenu.source = source;
  featureMenu.open = true;
}
