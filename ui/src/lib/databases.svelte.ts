// Reference databases for "Search the genes in my database". GBX never ships
// or downloads them: the user gets each file from its official site, after
// seeing the licence and the citation, and adds it here.
import { tools } from './tools.svelte';

export interface CatalogEntry {
  id: string; name: string; what: string; file: string; size: string; molecule: 'protein' | 'DNA';
  site: string; licenceName: string; licenceUrl: string; citation: string;
  /** ok: free to use with attribution; ask: terms to confirm with the curators; restricted: limits on who may use it */
  status: 'ok' | 'ask' | 'restricted'; note: string;
}

/** raise when entries are added, so the page opens once again after an update */
export const CATALOG_VERSION = 1;
export const CATALOG: CatalogEntry[] = [
  {
    id: 'swissprot', name: 'UniProtKB/Swiss-Prot', what: 'Proteins of all organisms reviewed by curators, with name and function. The general-purpose choice to give a name to a protein.',
    file: 'uniprot_sprot.fasta.gz (GBX reads it compressed)', size: 'about 90 MB, 570,000 proteins', molecule: 'protein',
    site: 'https://ftp.uniprot.org/pub/databases/uniprot/current_release/knowledgebase/complete/', licenceName: 'CC BY 4.0', licenceUrl: 'https://www.uniprot.org/help/license',
    citation: 'The UniProt Consortium. UniProt: the Universal Protein Knowledgebase in 2025. Nucleic Acids Res. 2025;53:D609–D617.',
    status: 'ok', note: 'Large: a whole genome against all of Swiss-Prot takes hours. Search the genes you ticked, or make a smaller file (for example only bacteria) on the UniProt site.',
  },
  {
    id: 'merops', name: 'MEROPS', what: 'Peptidases (proteases) and their inhibitors, classified in families.',
    file: 'pepunit.lib (peptidase units) or protease.lib (full length)', size: 'some MB', molecule: 'protein',
    site: 'https://www.ebi.ac.uk/merops/download_list.shtml', licenceName: 'GNU Library General Public License', licenceUrl: 'https://www.ebi.ac.uk/merops/about/availability.shtml',
    citation: 'Rawlings ND, Barrett AJ, Thomas PD, Huang X, Bateman A, Finn RD. The MEROPS database of proteolytic enzymes, their substrates and inhibitors in 2017. Nucleic Acids Res. 2018;46:D624–D632.',
    status: 'ok', note: '',
  },
  {
    id: 'tcdb', name: 'TCDB', what: 'Membrane transport proteins, classified by the Transporter Classification system.',
    file: 'the FASTA file of all TCDB proteins', size: 'about 10 MB', molecule: 'protein',
    site: 'https://www.tcdb.org/', licenceName: 'terms on the site', licenceUrl: 'https://www.tcdb.org/',
    citation: 'Saier MH Jr, Reddy VS, Moreno-Hagelsieb G, et al. The Transporter Classification Database (TCDB): 2021 update. Nucleic Acids Res. 2021;49:D461–D467.',
    status: 'ask', note: 'The site says the data are freely accessible but shows no licence text: read the terms on the site, and ask the curators if you plan to redistribute results.',
  },
  {
    id: 'vfdb', name: 'VFDB', what: 'Virulence factors of bacterial pathogens. The core set holds the experimentally verified ones.',
    file: 'the protein FASTA of the core dataset (set A)', size: 'some MB', molecule: 'protein',
    site: 'https://www.mgc.ac.cn/VFs/main.htm', licenceName: 'terms on the site', licenceUrl: 'https://www.mgc.ac.cn/VFs/main.htm',
    citation: 'Liu B, Zheng D, Zhou S, Chen L, Yang J. VFDB 2022: a general classification scheme for bacterial virulence factors. Nucleic Acids Res. 2022;50:D912–D917.',
    status: 'ask', note: 'Read the terms of use on the site before using it.',
  },
  {
    id: 'card', name: 'CARD', what: 'Antibiotic resistance genes and proteins, curated.',
    file: 'protein FASTA (protein homolog model) from the Data download', size: 'some MB', molecule: 'protein',
    site: 'https://card.mcmaster.ca/download', licenceName: 'CARD terms: commercial organisations need written permission', licenceUrl: 'https://card.mcmaster.ca/about',
    citation: 'Alcock BP, Huynh W, Chalil R, et al. CARD 2023: expanded curation, support for machine learning, and resistome prediction at the Comprehensive Antibiotic Resistance Database. Nucleic Acids Res. 2023;51:D690–D699.',
    status: 'restricted', note: 'For academic use. Any use by a commercial organisation, also for research, needs written permission from McMaster University. A similarity search alone does not replace the CARD tool (RGI), which also checks mutations.',
  },
];

export interface MyDb { name: string; path: string; added: string; version: string; source: string }
const KEY = 'gbx.databases', SEEN = 'gbx.databasesSeen';
function load(): MyDb[] {
  try { return JSON.parse(localStorage.getItem(KEY) ?? '[]') as MyDb[]; } catch { return []; }
}
export const dbs = $state({ open: false, list: load() });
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
/** true once after the first start and after an update that adds databases */
export function databasesAreNew(): boolean {
  try {
    if (Number(localStorage.getItem(SEEN) ?? 0) >= CATALOG_VERSION) return false;
    localStorage.setItem(SEEN, String(CATALOG_VERSION));
    return true;
  } catch { return false; }
}
/** open the search with one of the remembered files */
export const useDb = $state({ path: '', name: '' });
export function searchWith(d: MyDb) {
  useDb.path = d.path; useDb.name = d.version ? `${d.name} (${d.version})` : d.name;
  dbs.open = false;
  tools.dbOpen = true;
}
