// Annotation editing: add, change and delete features; save as GenBank.

import { noteHistory } from './tools.svelte';
import { call, isDesktop, saveText } from './api';
import { app, notify, selectFeature } from './store.svelte';
import { refreshSamples } from './samples.svelte';
import { clearPicks } from './selection.svelte';
import type { GenomeInfo } from './types';

export interface FeatureEdit {
  record?: number;
  kind?: string;
  start?: number;
  end?: number;
  strand?: number;
  qualifiers?: [string, string][];
}

/** Feature types offered in the editor, most common first. */
/** (promoters, terminators and RBS are `regulatory` with a /regulatory_class, as INSDC requires since 2014) */
export const EDIT_KINDS = ['CDS', 'gene', 'ncRNA', 'misc_RNA', 'tRNA', 'rRNA', 'regulatory', 'misc_feature', 'repeat_region', 'mobile_element', 'sig_peptide', 'rep_origin'];

function applied(g: GenomeInfo, fid: number | null, what: string) {
  app.genome = g;
  app.edits++;
  app.version++;
  // features are renumbered after a change: a list of ticked genes would point to other genes
  clearPicks();
  if (fid !== null) selectFeature(fid);
  else selectFeature(null);
  notify(`${what}. Counts are being recomputed; use Save annotation (GenBank) to keep the changes.`, 'info', 7000);
  refreshSamples();
}

export async function addFeature(e: FeatureEdit): Promise<boolean> {
  const g = app.genome;
  if (!g) return false;
  try {
    const r = await call<{ genome: GenomeInfo; featureId: number; canUndo?: boolean; canRedo?: boolean }>('add_feature', { genomeId: g.id, ...e });
    noteHistory(r);
    applied(r.genome, r.featureId, `Added ${e.kind}`);
    return true;
  } catch (err) {
    notify(`Cannot add the feature: ${err instanceof Error ? err.message : err}`, 'error', 8000);
    return false;
  }
}

export async function updateFeature(featureId: number, e: FeatureEdit): Promise<boolean> {
  const g = app.genome;
  if (!g) return false;
  try {
    const r = await call<{ genome: GenomeInfo; featureId: number; canUndo?: boolean; canRedo?: boolean }>('update_feature', { genomeId: g.id, featureId, ...e });
    noteHistory(r);
    applied(r.genome, r.featureId, 'Feature changed');
    return true;
  } catch (err) {
    notify(`Cannot change the feature: ${err instanceof Error ? err.message : err}`, 'error', 8000);
    return false;
  }
}

export async function deleteFeature(featureId: number): Promise<boolean> {
  const g = app.genome;
  if (!g) return false;
  try {
    const r = await call<{ genome: GenomeInfo; canUndo?: boolean; canRedo?: boolean }>('delete_feature', { genomeId: g.id, featureId });
    noteHistory(r);
    applied(r.genome, null, 'Feature deleted');
    return true;
  } catch (err) {
    notify(`Cannot delete the feature: ${err instanceof Error ? err.message : err}`, 'error', 8000);
    return false;
  }
}

/** Save the whole annotation (all records) as a GenBank file. */
export async function exportGenbank(): Promise<void> {
  const g = app.genome;
  if (!g) return;
  const base = g.name.replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  try {
    let ok: boolean;
    if (isDesktop) {
      const { save } = await import('@tauri-apps/plugin-dialog');
      const path = await save({ defaultPath: `${base}_edited.gbk`, filters: [{ name: 'GenBank', extensions: ['gbk', 'gb', 'gbff'] }] });
      if (!path) return;
      await call('export_genbank', { genomeId: g.id, path });
      ok = true;
    } else {
      const text = await call<string>('export_genbank', { genomeId: g.id });
      ok = await saveText(`${base}_edited.gbk`, text, 'gbk', 'GenBank');
    }
    if (ok) {
      app.edits = 0;
      notify('Annotation saved as GenBank');
    }
  } catch (err) {
    notify(`Cannot save GenBank: ${err instanceof Error ? err.message : err}`, 'error', 8000);
  }
}
