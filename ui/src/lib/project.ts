// Projects: a small JSON file (.gbx) with the genome, the BAM files and
// their conditions, the settings and the current position.

import { call, isDesktop, saveText } from './api';
import { app, currentRecord, notify, saveSettings, showRecord } from './store.svelte';
import { rna, addBams, refreshSamples } from './samples.svelte';
import type { GenomeInfo } from './types';
import { readBookmarks, type Bookmark } from './bookmarks';
import { pred } from './predict.svelte';
import { readNotes, type LocusNote } from './notebook';
import { tracks, addTrackPaths, isTrackFile } from './tracks.svelte';
import { evidenceTsv, parseRegulatoryEvidence } from './regulation';

export interface ProjectFile {
  locus: 1;
  savedAt: string;
  genome: string;
  samples: { path: string; name: string; condition: string; batch?: string }[];
  rna: { library: string; normalize: boolean; scale: string; unit: string; minMapq: number; countMultimapping: boolean; groupTracks?: boolean; deMethod?: 'builtin' | 'deseq2'; compare?: [string, string]; fdr?: number; lfcThreshold?: number; deTest?: string; useBatch?: boolean };
  view: { record: string; start: number; end: number } | null;
  settings: typeof app.settings;
  bookmarks?: Bookmark[];
  notes?: LocusNote[];
  fileTracks?: { path: string; hidden: boolean }[];
  regulatoryEvidenceTsv?: string;
}

export const PROJECT_EXT = 'gbx';

export function buildProject(): ProjectFile | null {
  const g = app.genome;
  if (!g) return null;
  const rec = currentRecord();
  return {
    locus: 1,
    savedAt: new Date().toISOString(),
    genome: g.path,
    samples: rna.samples.map((s) => ({ path: s.path, name: s.name, condition: s.condition, ...(s.batch ? { batch: s.batch } : {}) })),
    rna: {
      library: rna.library,
      normalize: rna.normalize,
      scale: rna.scale,
      unit: rna.unit,
      minMapq: rna.minMapq,
      countMultimapping: rna.countMultimapping,
      groupTracks: rna.groupTracks,
      deMethod: rna.deMethod,
      compare: [rna.deB, rna.deA],
      fdr: rna.fdr,
      lfcThreshold: rna.lfcThreshold,
      deTest: rna.deTest,
      useBatch: rna.useBatch,
    },
    view: rec ? { record: rec.name, start: Math.round(app.start), end: Math.round(app.end) } : null,
    settings: { ...app.settings },
    bookmarks: [...app.bookmarks],
    ...(app.notes.length ? { notes: [...app.notes] } : {}),
    fileTracks: tracks.list.flatMap((track) => {
      const path = tracks.filePaths[track.id];
      return path ? [{ path, hidden: tracks.hidden.includes(track.id) }] : [];
    }),
    ...(pred.evidence.length ? { regulatoryEvidenceTsv: evidenceTsv(pred.evidence) } : {}),
  };
}

export async function saveProject(): Promise<void> {
  const p = buildProject();
  if (!p) return;
  const base = (app.genome?.name ?? 'progetto').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  if (!isDesktop && !p.genome.includes('/') && !p.genome.includes('\\')) {
    notify('In the browser the project does not know where the genome file is: save it from the desktop app to keep the full path', 'info', 7000);
  }
  const genomeId = app.genome?.id;
  try {
    const contents = JSON.stringify(p, null, 2);
    if (new TextEncoder().encode(contents).length > 20_000_000) {
      notify('Project exceeds the 20 MB reader limit. Export the notebook and evidence separately before reducing the project.', 'error', 9000);
      return;
    }
    if (await saveText(`${base}.${PROJECT_EXT}`, contents, PROJECT_EXT, 'GBX project')) {
      if (app.genome?.id !== genomeId) return;
      if (JSON.stringify(app.notes) === JSON.stringify(p.notes ?? [])) app.notesDirty = false;
      const issues = [];
      const sessionTracks = tracks.list.length - (p.fileTracks?.length ?? 0);
      if (sessionTracks > 0) issues.push(`${sessionTracks} session-only tracks need to be reopened or rebuilt`);
      if (app.edits) issues.push('save GenBank separately to keep annotation edits');
      if (app.noteDraft?.body.trim()) issues.push('record the open note draft to save it');
      notify(issues.length ? `Project saved. ${issues.join('. ')}.` : 'Project saved');
    }
  } catch (e) {
    notify(`Could not save project: ${e instanceof Error ? e.message : e}`, 'error', 9000);
  }
}

function dirname(path: string): string {
  const i = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'));
  return i >= 0 ? path.slice(0, i + 1) : '';
}
function basename(path: string): string {
  return path.slice(Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\')) + 1);
}

/** Find a file of the project: its saved path, or the same name next to the project file. */
async function resolve(path: string, projectPath: string): Promise<string | null> {
  if (await call<boolean>('file_exists', { path })) return path;
  const alt = dirname(projectPath) + basename(path);
  if (alt !== path && (await call<boolean>('file_exists', { path: alt }))) return alt;
  return null;
}

/** Open a project. `onGenome` installs the genome in the interface. */
export async function loadProject(text: string, projectPath: string, onGenome: (g: GenomeInfo) => void): Promise<void> {
  let p: ProjectFile;
  try {
    p = JSON.parse(text);
  } catch {
    throw new Error('the project file cannot be read');
  }
  if (!p || p.locus !== 1 || typeof p.genome !== 'string' || !p.genome) throw new Error('this is not a GBX project');
  const gpath = await resolve(p.genome, projectPath);
  if (!gpath) throw new Error(`cannot find the genome of the project: ${p.genome}`);
  const g = await call<GenomeInfo>('open_path', { path: gpath });
  // settings first, so the view draws with them
  if (p.settings) {
    // what a project brings: how the data are shown. Light or dark, size and look stay those of this computer.
    for (const k of ['appearance', 'showArtwork', 'standBanter', 'standLanguage']) delete (p.settings as unknown as Record<string, unknown>)[k];
    app.settings = { ...app.settings, ...p.settings, theme: app.settings.theme, checkUpdates: app.settings.checkUpdates, threads: app.settings.threads, seqStripAlways: app.settings.seqStripAlways, uiScale: app.settings.uiScale };
    saveSettings();
  }
  const r = p.rna ?? ({} as ProjectFile['rna']);
  rna.library = (r.library as typeof rna.library) ?? 'auto';
  rna.normalize = r.normalize ?? true;
  rna.scale = (r.scale as typeof rna.scale) ?? 'linear';
  rna.unit = (r.unit as typeof rna.unit) ?? 'cpm';
  rna.minMapq = r.minMapq ?? 0;
  rna.countMultimapping = r.countMultimapping ?? false;
  rna.groupTracks = r.groupTracks ?? false;
  rna.fdr = r.fdr ?? 0.05;
  rna.deMethod = r.deMethod === 'deseq2' ? 'deseq2' : 'builtin';
  onGenome(g);
  app.bookmarks = readBookmarks(p.bookmarks, g.records);
  app.notes = readNotes(p.notes, g.records);
  let evidenceError = '';
  if (typeof p.regulatoryEvidenceTsv === 'string') {
    try {
      pred.evidence = parseRegulatoryEvidence(p.regulatoryEvidenceTsv, g.records);
    } catch (e) {
      evidenceError = e instanceof Error ? e.message : String(e);
    }
  }
  // the compared conditions, once the samples (and their conditions) are back
  rna.lfcThreshold = Number(r.lfcThreshold) > 0 ? Number(r.lfcThreshold) : 0;
  rna.deTest = r.deTest === 'any' ? 'any' : 'pair';
  rna.useBatch = r.useBatch === true;
  if (r.compare) {
    rna.deB = r.compare[0];
    rna.deA = r.compare[1];
  }
  const missing: string[] = [];
  const found: { path: string; name: string; condition: string; batch?: string }[] = [];
  for (const s of p.samples ?? []) {
    const sp = await resolve(s.path, projectPath);
    if (sp) found.push({ ...s, path: sp });
    else missing.push(basename(s.path));
  }
  if (found.length) {
    await addBams(found.map((s) => s.path));
    // restore names and conditions by path
    for (const s of rna.samples) {
      const f = found.find((x) => x.path === s.path);
      if (f) {
        s.name = f.name;
        s.condition = f.condition;
        s.batch = typeof f.batch === 'string' ? f.batch : '';
      }
    }
    await refreshSamples();
  }
  if (p.view) {
    const ri = g.records.findIndex((x) => x.name === p.view!.record);
    if (ri >= 0) showRecord(ri, p.view.start, p.view.end);
  }
  const trackIssues: string[] = [];
  for (const saved of Array.isArray(p.fileTracks) ? p.fileTracks : []) {
    if (!saved || typeof saved.path !== 'string' || !isTrackFile(saved.path)) continue;
    try {
      const path = await resolve(saved.path, projectPath);
      const [track] = path ? await addTrackPaths([path], true) : [];
      if (!track) { trackIssues.push(basename(saved.path)); continue; }
      if (saved.hidden === true) tracks.hidden = [...tracks.hidden, track.id];
    } catch {
      trackIssues.push(basename(saved.path));
    }
  }
  const rejected = found.filter((candidate) => !rna.samples.some((s) => s.path === candidate.path));
  const issues = [];
  if (trackIssues.length) issues.push(`${trackIssues.length} tracks could not be restored (${trackIssues.slice(0, 3).join(', ')})`);
  if (rejected.length) issues.push(`${rejected.length} BAM files could not be loaded (${rejected.slice(0, 3).map((s) => s.name).join(', ')})`);
  if (missing.length) issues.push(`${missing.length} BAM files are missing (${missing.slice(0, 3).join(', ')})`);
  if (evidenceError) issues.push(`regulatory evidence was skipped (${evidenceError})`);
  if (issues.length) notify(`Project opened with issues: ${issues.join('. ')}`, 'error', 9000);
  else notify(`Project opened: ${g.name}${found.length ? ` with ${found.length} samples` : ''}`);
}
