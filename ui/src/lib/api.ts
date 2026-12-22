// Bridge to the Rust engine. In the desktop app it goes through Tauri;
// in a normal browser it calls the development server over HTTP.

import type { GenomeInfo } from './types';

export const isDesktop = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export async function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<T>('api_call', { cmd, args });
  }
  const res = await fetch(`/api/${cmd}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(args),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json() as Promise<T>;
}

export const GENOME_EXTENSIONS = ['gb', 'gbk', 'gbff', 'genbank', 'gbf', 'embl', 'emb', 'gff', 'gff3', 'fa', 'fasta', 'fna', 'fas', 'gz'];
export const PROJECT_EXTENSIONS = ['gbx', 'locus'];

/** Show the system open dialog (desktop); returns the chosen path. */
export async function chooseFile(): Promise<string | null> {
  const { open } = await import('@tauri-apps/plugin-dialog');
  const path = await open({
    multiple: false,
    directory: false,
    filters: [
      { name: 'Genomes and projects (GenBank, EMBL, GFF3, FASTA, .gbx)', extensions: [...GENOME_EXTENSIONS, ...PROJECT_EXTENSIONS] },
      { name: 'Tracks for the open genome (BED, bedGraph, WIG, VCF)', extensions: ['bed', 'bedgraph', 'bdg', 'wig', 'vcf', 'gz'] },
      { name: 'All files', extensions: ['*'] },
    ],
  });
  if (!path || Array.isArray(path)) return null;
  return path;
}

export function openPath(path: string): Promise<GenomeInfo> {
  return call<GenomeInfo>('open_path', { path });
}

/** Browser mode: send the file contents to the development server. */
export async function openFileObject(file: File): Promise<GenomeInfo> {
  const res = await fetch(`/api/open_bytes?name=${encodeURIComponent(file.name)}`, {
    method: 'POST',
    body: await file.arrayBuffer(),
  });
  if (!res.ok) throw new Error(await res.text());
  return res.json();
}

/** Save the feature table as CSV: save dialog on desktop, download in a browser. */
export async function exportCsv(genomeId: number, suggestedName: string, ids?: number[]): Promise<boolean> {
  if (isDesktop) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: suggestedName, filters: [{ name: 'CSV', extensions: ['csv'] }] });
    if (!path) return false;
    await call('export_csv', { genomeId, path, ids });
    return true;
  }
  const csv = await call<string>('features_csv', { genomeId, path: '', ids });
  const url = URL.createObjectURL(new Blob([csv], { type: 'text/csv' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = suggestedName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

export async function copyText(text: string): Promise<void> {
  await navigator.clipboard.writeText(text);
}

/** Save text to a file: save dialog on desktop, download in a browser. */
export async function saveText(suggestedName: string, text: string, ext: string, label: string): Promise<boolean> {
  if (isDesktop) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: suggestedName, filters: [{ name: label, extensions: [ext] }] });
    if (!path) return false;
    await call('write_text', { path, text });
    return true;
  }
  const url = URL.createObjectURL(new Blob([text], { type: 'text/plain' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = suggestedName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

/** Save a table as an Excel workbook: save dialog on desktop, download in a browser. */
export async function saveXlsx(suggestedName: string, sheet: string, headers: string[], rows: (string | number | null)[][], more: [string, string[], (string | number | null)[][]][] = []): Promise<boolean> {
  if (isDesktop) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: suggestedName, filters: [{ name: 'Excel workbook', extensions: ['xlsx'] }] });
    if (!path) return false;
    await call('write_xlsx', { sheet, headers, rows, path, more });
    return true;
  }
  const r = await call<{ base64: string }>('write_xlsx', { sheet, headers, rows, more });
  const bytes = Uint8Array.from(atob(r.base64), (c) => c.charCodeAt(0));
  const url = URL.createObjectURL(new Blob([bytes], { type: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = suggestedName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

/** Folder of the bundled example data. */
export async function exampleDir(): Promise<string> {
  if (isDesktop) {
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<string>('example_dir');
  }
  return call<string>('example_dir');
}
