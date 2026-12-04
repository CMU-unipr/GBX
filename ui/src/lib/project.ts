// Projects: a small JSON file (.gbx) with the genome, the BAM files and
// their conditions, the settings and the current position.

import { call, isDesktop, saveText } from './api';
import { app, currentRecord, notify, saveSettings, showRecord } from './store.svelte';
import { rna, addBams, refreshSamples } from './samples.svelte';
import type { GenomeInfo } from './types';

export interface ProjectFile {
  locus: 1;
  savedAt: string;
  genome: string;
  samples: { path: string; name: string; condition: string }[];
  rna: { library: string; normalize: boolean; scale: string; unit: string; minMapq: number; countMultimapping: boolean; groupTracks?: boolean; compare?: [string, string]; fdr?: number };
  view: { record: string; start: number; end: number } | null;
  settings: typeof app.settings;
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
    samples: rna.samples.map((s) => ({ path: s.path, name: s.name, condition: s.condition })),
    rna: {
      library: rna.library,
      normalize: rna.normalize,
      scale: rna.scale,
      unit: rna.unit,
      minMapq: rna.minMapq,
      countMultimapping: rna.countMultimapping,
      groupTracks: rna.groupTracks,
      compare: [rna.deB, rna.deA],
      fdr: rna.fdr,
    },
    view: rec ? { record: rec.name, start: Math.round(app.start), end: Math.round(app.end) } : null,
    settings: { ...app.settings },
  };
}

export async function saveProject(): Promise<void> {
  const p = buildProject();
  if (!p) return;
  const base = (app.genome?.name ?? 'progetto').replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '');
  if (!isDesktop && !p.genome.includes('/') && !p.genome.includes('\\')) {
    notify('In the browser the project does not know where the genome file is: save it from the desktop app to keep the full path', 'info', 7000);
  }
  if (await saveText(`${base}.${PROJECT_EXT}`, JSON.stringify(p, null, 2), PROJECT_EXT, 'GBX project')) {
    notify('Project saved');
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
  if (p.locus !== 1 || !p.genome) throw new Error('this is not a GBX project');
  const gpath = await resolve(p.genome, projectPath);
  if (!gpath) throw new Error(`cannot find the genome of the project: ${p.genome}`);
  const g = await call<GenomeInfo>('open_path', { path: gpath });
  // settings first, so the view draws with them
  if (p.settings) {
    app.settings = { ...app.settings, ...p.settings };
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
  onGenome(g);
  // the compared conditions, once the samples (and their conditions) are back
  if (r.compare) {
    rna.deB = r.compare[0];
    rna.deA = r.compare[1];
  }
  const missing: string[] = [];
  const found: { path: string; name: string; condition: string }[] = [];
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
      }
    }
    await refreshSamples();
  }
  if (p.view) {
    const ri = g.records.findIndex((x) => x.name === p.view!.record);
    if (ri >= 0) showRecord(ri, p.view.start, p.view.end);
  }
  if (missing.length) notify(`Project opened, but ${missing.length} BAM files are missing: ${missing.slice(0, 3).join(', ')}`, 'error', 9000);
  else notify(`Project opened: ${g.name}${found.length ? ` with ${found.length} samples` : ''}`);
}
