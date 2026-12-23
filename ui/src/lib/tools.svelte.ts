// Whole-genome tools opened from the Analyses menu: exports, search in a
// database of the user, and undo / redo of annotation edits.
import { call, saveText, isDesktop } from './api';
import { app, notify, selectFeature } from './store.svelte';
import { clearPicks } from './selection.svelte';
import { refreshSamples } from './samples.svelte';
import { num } from './format';
import { slug } from './figure';
import type { GenomeInfo } from './types';

export const tools = $state({ exportOpen: false, dbOpen: false, coordsOpen: false, hist: {} as Record<number, { undo: boolean; redo: boolean }> });
/** whether the open genome has annotation changes to undo or to do again */
export const history = () => tools.hist[app.genome?.id ?? -1] ?? { undo: false, redo: false };

export type SetKind = 'genes' | 'cds' | 'proteins' | 'intergenic' | 'upstream' | 'gff3';
const SETS: Record<SetKind, { suffix: string; ext: string; label: string; what: string }> = {
  genes: { suffix: 'genes', ext: 'fna', label: 'FASTA (DNA)', what: 'gene sequences' },
  cds: { suffix: 'cds', ext: 'fna', label: 'FASTA (DNA)', what: 'coding sequences' },
  proteins: { suffix: 'proteins', ext: 'faa', label: 'FASTA (protein)', what: 'proteins' },
  intergenic: { suffix: 'intergenic', ext: 'fna', label: 'FASTA (DNA)', what: 'intergenic regions' },
  upstream: { suffix: 'upstream', ext: 'fna', label: 'FASTA (DNA)', what: 'upstream regions' },
  gff3: { suffix: 'annotation', ext: 'gff3', label: 'GFF3 annotation', what: 'annotation lines' },
};

/** Save one whole set of sequences (or the GFF3 annotation) of the open genome. */
export async function exportSet(what: SetKind, o: { length?: number; minLength?: number } = {}) {
  const g = app.genome;
  if (!g) return;
  const s = SETS[what];
  const name = `${slug(g.name)}_${s.suffix}${what === 'upstream' ? `_${o.length ?? 300}bp` : ''}.${s.ext}`;
  try {
    let n: number;
    if (isDesktop) {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({ defaultPath: name, filters: [{ name: s.label, extensions: [s.ext] }] });
      if (!path) return;
      n = (await call<{ count: number }>('export_set', { genomeId: g.id, what, path, ...o })).count;
    } else {
      const r = await call<{ count: number; text: string }>('export_set', { genomeId: g.id, what, ...o });
      n = r.count;
      await saveText(name, r.text, s.ext, s.label);
    }
    notify(`Saved ${num(n)} ${s.what}`);
  } catch (e) {
    notify(`Cannot save: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  }
}

type EditResult = { genome: GenomeInfo; featureId: number | null; canUndo: boolean; canRedo: boolean };
/** called after every annotation change with the answer of the engine */
export function noteHistory(r: { canUndo?: boolean; canRedo?: boolean }) {
  if (app.genome) tools.hist[app.genome.id] = { undo: !!r.canUndo, redo: !!r.canRedo };
}
async function step(cmd: 'undo_edit' | 'redo_edit') {
  const g = app.genome;
  if (!g) return;
  try {
    const r = await call<EditResult>(cmd, { genomeId: g.id });
    app.genome = r.genome;
    app.edits = Math.max(0, app.edits + (cmd === 'undo_edit' ? -1 : 1));
    app.version++;
    clearPicks();
    selectFeature(null);
    noteHistory(r);
    notify(cmd === 'undo_edit' ? 'Last annotation change undone' : 'Annotation change done again', 'info', 4000);
    refreshSamples();
  } catch (e) {
    notify(`${e instanceof Error ? e.message : e}`, 'error', 6000);
  }
}
export const undoEdit = () => step('undo_edit');
export const redoEdit = () => step('redo_edit');

/** best hits of the last database search, shown in the gene list and in the view */
export const dbHits = $state({ key: '', name: '', byId: {} as Record<number, { hit: string; description: string; identity: number }> });
export const hitsKey = () => `${app.genome?.id}:${app.version}`;
/** the hits, if they belong to the open genome as it is now */
export const currentHits = () => (dbHits.key && dbHits.key === hitsKey() ? dbHits : null);
export function clearHits() { dbHits.key = ''; dbHits.byId = {}; }
