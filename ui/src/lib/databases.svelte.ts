// Reference databases for "Search the genes in my database". GBX ships none:
// each file is fetched from its official site only when the user asks, after
// seeing its licence, and kept in a folder of the user.
import { call } from './api';
import { notify } from './store.svelte';
import { tools } from './tools.svelte';
import { REFS } from './references';

export interface CatalogEntry {
  id: string; name: string; what: string; contents: string;
  /** GBX can fetch the file itself (fixed official address, known to the engine) */
  direct: boolean;
  site: string; licenceName: string; licenceUrl: string; ref: string;
  /** ok: free to use with attribution; ask: terms to read on the site; restricted: limits on who may use it */
  status: 'ok' | 'ask' | 'restricted'; note: string;
}

/** raise when entries are added, so the welcome page points at them again after an update */
export const CATALOG_VERSION = 2;
export const CATALOG: CatalogEntry[] = [
  {
    id: 'swissprot', name: 'UniProtKB/Swiss-Prot', what: 'Proteins of all organisms reviewed by curators, with name and function: the general choice to give a name to a protein.',
    contents: 'about 570,000 proteins', direct: true,
    site: 'https://www.uniprot.org/help/downloads', licenceName: 'CC BY 4.0', licenceUrl: 'https://www.uniprot.org/help/license', ref: 'uniprot2025',
    status: 'ok', note: 'It is large: searching a whole genome takes a while (the search shows the time left and can be stopped). Searching only the genes you ticked is quick.',
  },
  {
    id: 'tcdb', name: 'TCDB', what: 'Membrane transport proteins, classified by the Transporter Classification system (TC numbers).',
    contents: 'about 24,000 proteins', direct: true,
    site: 'https://www.tcdb.org/download.php', licenceName: 'terms on the site', licenceUrl: 'https://www.tcdb.org/', ref: 'tcdb2021',
    status: 'ask', note: 'The site says the data are freely accessible but shows no licence text: read its terms, and ask the curators before redistributing the data.',
  },
  {
    id: 'merops', name: 'MEROPS', what: 'Peptidases (proteases) and their inhibitors, classified in families. GBX uses the search library of MEROPS (one sequence per peptidase type).',
    contents: 'about 4,900 proteins', direct: true,
    site: 'https://www.ebi.ac.uk/merops/download_list.shtml', licenceName: 'GNU Library General Public License', licenceUrl: 'https://www.ebi.ac.uk/merops/about/availability.shtml', ref: 'merops2018',
    status: 'ok', note: '',
  },
  {
    id: 'vfdb', name: 'VFDB', what: 'Virulence factors of bacterial pathogens. The core set (set A) holds the experimentally verified ones.',
    contents: 'core set: some thousands of proteins', direct: false,
    site: 'https://www.mgc.ac.cn/VFs/download.htm', licenceName: 'terms on the site', licenceUrl: 'https://www.mgc.ac.cn/VFs/main.htm', ref: 'vfdb2022',
    status: 'ask', note: 'The site does not allow programs to fetch its files: download "protein sequences of core dataset" in your browser, then add the file here.',
  },
  {
    id: 'card', name: 'CARD', what: 'Antibiotic resistance genes and proteins, curated.',
    contents: 'some thousands of proteins', direct: false,
    site: 'https://card.mcmaster.ca/download', licenceName: 'CARD terms', licenceUrl: 'https://card.mcmaster.ca/about', ref: 'card2023',
    status: 'restricted', note: 'For academic use: any use by a company needs written permission from McMaster University. Download "CARD Data", unpack it, and add protein_fasta_protein_homolog_model.fasta. A similarity search does not replace the CARD tool (RGI), which also checks mutations.',
  },
];
export const citation = (c: CatalogEntry) => `${REFS[c.ref].full} https://doi.org/${REFS[c.ref].doi}`;

export interface DbFile { id: string; url: string; path: string; present: boolean; bytes: number | null; downloaded: number | null; modified: string | null; running: boolean; received: number | null; total: number | null; error: string | null }
export interface Remote { bytes: number | null; modified: string | null; checking: boolean; error: string }
export interface MyDb { name: string; path: string; added: string; version: string; source: string }

const KEY = 'gbx.databases', SEEN = 'gbx.databasesSeen';
function load(): MyDb[] {
  try { return JSON.parse(localStorage.getItem(KEY) ?? '[]') as MyDb[]; } catch { return []; }
}
export const dbs = $state({ open: false, list: load(), folder: '', files: {} as Record<string, DbFile>, remote: {} as Record<string, Remote> });
function store() {
  try { localStorage.setItem(KEY, JSON.stringify(dbs.list)); } catch { /* private mode */ }
}
export function addDb(d: MyDb) {
  dbs.list = [d, ...dbs.list.filter((x) => x.path !== d.path)];
  store();
}
export function removeDb(path: string) {
  dbs.list = dbs.list.filter((x) => x.path !== path);
  store();
}
export function setVersion(path: string, version: string) {
  const d = dbs.list.find((x) => x.path === path);
  if (d) { d.version = version; store(); }
}
/** true until the user has seen the databases of this version of the list */
export function databasesAreNew(mark = false): boolean {
  try {
    const isNew = Number(localStorage.getItem(SEEN) ?? 0) < CATALOG_VERSION;
    if (mark) localStorage.setItem(SEEN, String(CATALOG_VERSION));
    return isNew;
  } catch { return false; }
}

export const MB = (b: number | null | undefined) => (b ? (b >= 1e9 ? `${(b / 1e9).toFixed(1)} GB` : b >= 1e6 ? `${(b / 1e6).toFixed(b < 1e7 ? 1 : 0)} MB` : `${Math.max(1, Math.round(b / 1e3))} kB`) : '');
export const day = (v: string | number | null | undefined) => {
  if (!v) return '';
  const d = typeof v === 'number' ? new Date(v * 1000) : new Date(v);
  return Number.isNaN(d.getTime()) ? '' : d.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
};

let timer: ReturnType<typeof setInterval> | null = null;
/** files in the folder and running downloads; keeps looking while one runs */
export async function refreshFiles() {
  try {
    const r = await call<{ folder: string; files: DbFile[] }>('db_files');
    dbs.folder = r.folder;
    const before = dbs.files;
    dbs.files = Object.fromEntries(r.files.map((f) => [f.id, f]));
    for (const f of r.files) {
      if (before[f.id]?.running && !f.running) {
        const name = CATALOG.find((c) => c.id === f.id)?.name ?? f.id;
        if (f.error && f.error !== 'stopped') notify(`${name}: ${f.error}.`, 'error', 12000);
        else if (!f.error) notify(`${name} downloaded (${MB(f.bytes)}). It is ready in "Search the genes in my database".`, 'info', 9000);
      }
    }
    const running = r.files.some((f) => f.running);
    if (running && !timer) timer = setInterval(() => void refreshFiles(), 700);
    if (!running && timer) { clearInterval(timer); timer = null; }
  } catch { /* the engine is not reachable */ }
}
export async function download(id: string) {
  try {
    await call('db_download', { id });
    await refreshFiles();
  } catch (e) {
    notify(`Cannot start the download: ${e instanceof Error ? e.message : e}`, 'error', 9000);
  }
}
export async function stopDownload(id: string) {
  await call('db_download_stop', { id }).catch(() => {});
}
/** size and date of the file on the official site (asks the site, only when the user wants) */
export async function checkRemote(id: string) {
  dbs.remote[id] = { bytes: dbs.remote[id]?.bytes ?? null, modified: dbs.remote[id]?.modified ?? null, checking: true, error: '' };
  try {
    const r = await call<{ bytes: number | null; modified: string | null }>('db_remote', { id });
    dbs.remote[id] = { ...r, checking: false, error: '' };
  } catch (e) {
    dbs.remote[id] = { bytes: null, modified: null, checking: false, error: String(e instanceof Error ? e.message : e) };
  }
}
/** the site has a newer file than the one downloaded */
export function isOutdated(id: string): boolean {
  const f = dbs.files[id], r = dbs.remote[id];
  if (!f?.present || !r?.modified || !f.modified) return false;
  return new Date(r.modified).getTime() > new Date(f.modified).getTime() + 1000;
}
/** every database ready to be searched: downloaded public ones, then the user's files */
export function ready(): { name: string; path: string; label: string }[] {
  const pub = CATALOG.filter((c) => dbs.files[c.id]?.present).map((c) => {
    const f = dbs.files[c.id];
    return { name: c.name, path: f.path, label: `${c.name} (release of ${day(f.modified) || day(f.downloaded)})` };
  });
  return [...pub, ...dbs.list.map((d) => ({ name: d.name, path: d.path, label: d.version ? `${d.name} (${d.version})` : d.name }))];
}

/** open the search with one database already chosen */
export const useDb = $state({ path: '', name: '' });
export function searchWith(path: string, label: string) {
  useDb.path = path; useDb.name = label;
  dbs.open = false;
  tools.dbOpen = true;
}
