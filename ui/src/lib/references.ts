// Papers behind the methods of GBX. Every entry was checked against the
// publisher record (PubMed or Crossref) in December 2026: title, authors,
// year and DOI. In the guide, write {{key}} to cite one.

export interface Reference { short: string; full: string; doi: string; topic: string }

export const REFS: Record<string, Reference> = {
  hawley1983: { topic: 'Promoters', short: 'Hawley & McClure 1983', full: 'Hawley DK, McClure WR. Compilation and analysis of Escherichia coli promoter DNA sequences. Nucleic Acids Res. 1983;11(8):2237–2255.', doi: '10.1093/nar/11.8.2237' },
  harley1987: { topic: 'Promoters', short: 'Harley & Reynolds 1987', full: 'Harley CB, Reynolds RP. Analysis of E. coli promoter sequences. Nucleic Acids Res. 1987;15(5):2343–2361.', doi: '10.1093/nar/15.5.2343' },
  shine1974: { topic: 'Ribosome binding sites', short: 'Shine & Dalgarno 1974', full: "Shine J, Dalgarno L. The 3'-terminal sequence of Escherichia coli 16S ribosomal RNA: complementarity to nonsense triplets and ribosome binding sites. Proc Natl Acad Sci USA. 1974;71(4):1342–1346.", doi: '10.1073/pnas.71.4.1342' },
  carafa1990: { topic: 'Terminators', short: "d'Aubenton Carafa et al. 1990", full: "d'Aubenton Carafa Y, Brody E, Thermes C. Prediction of rho-independent Escherichia coli transcription terminators. J Mol Biol. 1990;216(4):835–858.", doi: '10.1016/S0022-2836(99)80005-9' },
  kingsford2007: { topic: 'Terminators', short: 'Kingsford et al. 2007', full: 'Kingsford CL, Ayanbule K, Salzberg SL. Rapid, accurate, computational discovery of Rho-independent transcription terminators illuminates their relationship to DNA uptake. Genome Biol. 2007;8(2):R22.', doi: '10.1186/gb-2007-8-2-r22' },
  salgado2000: { topic: 'Operons and transcription units', short: 'Salgado et al. 2000', full: 'Salgado H, Moreno-Hagelsieb G, Smith TF, Collado-Vides J. Operons in Escherichia coli: genomic analyses and predictions. Proc Natl Acad Sci USA. 2000;97(12):6652–6657.', doi: '10.1073/pnas.110147297' },
  moreno2002: { topic: 'Operons and transcription units', short: 'Moreno-Hagelsieb & Collado-Vides 2002', full: 'Moreno-Hagelsieb G, Collado-Vides J. A powerful non-homology method for the prediction of operons in prokaryotes. Bioinformatics. 2002;18(suppl 1):S329–S336.', doi: '10.1093/bioinformatics/18.suppl_1.S329' },
  conway2014: { topic: 'Operons and transcription units', short: 'Conway et al. 2014', full: 'Conway T, Creecy JP, Maddox SM, et al. Unprecedented high-resolution view of bacterial operon architecture revealed by RNA sequencing. mBio. 2014;5(4):e01442-14.', doi: '10.1128/mBio.01442-14' },
  sharma2010: { topic: 'Operons and transcription units', short: 'Sharma et al. 2010', full: 'Sharma CM, Hoffmann S, Darfeuille F, et al. The primary transcriptome of the major human pathogen Helicobacter pylori. Nature. 2010;464(7286):250–255.', doi: '10.1038/nature08756' },
  ettwiller2016: { topic: 'Operons and transcription units', short: 'Ettwiller et al. 2016', full: 'Ettwiller L, Buswell J, Yigit E, Schildkraut I. A novel enrichment strategy reveals unprecedented number of novel transcription start sites at single base resolution in a model prokaryote and the gut microbiome. BMC Genomics. 2016;17:199.', doi: '10.1186/s12864-016-2539-z' },
  stormo2000: { topic: 'Motifs', short: 'Stormo 2000', full: 'Stormo GD. DNA binding sites: representation and discovery. Bioinformatics. 2000;16(1):16–23.', doi: '10.1093/bioinformatics/16.1.16' },
  wasserman2004: { topic: 'Motifs', short: 'Wasserman & Sandelin 2004', full: 'Wasserman WW, Sandelin A. Applied bioinformatics for the identification of regulatory elements. Nat Rev Genet. 2004;5(4):276–287.', doi: '10.1038/nrg1315' },
  smith1981: { topic: 'Sequence similarity', short: 'Smith & Waterman 1981', full: 'Smith TF, Waterman MS. Identification of common molecular subsequences. J Mol Biol. 1981;147(1):195–197.', doi: '10.1016/0022-2836(81)90087-5' },
  henikoff1992: { topic: 'Sequence similarity', short: 'Henikoff & Henikoff 1992', full: 'Henikoff S, Henikoff JG. Amino acid substitution matrices from protein blocks. Proc Natl Acad Sci USA. 1992;89(22):10915–10919.', doi: '10.1073/pnas.89.22.10915' },
  karlin1990: { topic: 'Sequence similarity', short: 'Karlin & Altschul 1990', full: 'Karlin S, Altschul SF. Methods for assessing the statistical significance of molecular sequence features by using general scoring schemes. Proc Natl Acad Sci USA. 1990;87(6):2264–2268.', doi: '10.1073/pnas.87.6.2264' },
  altschul1997: { topic: 'Sequence similarity', short: 'Altschul et al. 1997', full: 'Altschul SF, Madden TL, Schäffer AA, Zhang J, Zhang Z, Miller W, Lipman DJ. Gapped BLAST and PSI-BLAST: a new generation of protein database search programs. Nucleic Acids Res. 1997;25(17):3389–3402.', doi: '10.1093/nar/25.17.3389' },
  tatusov1997: { topic: 'Sequence similarity', short: 'Tatusov et al. 1997', full: 'Tatusov RL, Koonin EV, Lipman DJ. A genomic perspective on protein families. Science. 1997;278(5338):631–637.', doi: '10.1126/science.278.5338.631' },
  moreno2008: { topic: 'Sequence similarity', short: 'Moreno-Hagelsieb & Latimer 2008', full: 'Moreno-Hagelsieb G, Latimer K. Choosing BLAST options for better detection of orthologs as reciprocal best hits. Bioinformatics. 2008;24(3):319–324.', doi: '10.1093/bioinformatics/btm585' },
  blum2025: { topic: 'Sequence similarity', short: 'Blum et al. 2025', full: 'Blum M, Andreeva A, Florentino LC, et al. InterPro: the protein sequence classification resource in 2025. Nucleic Acids Res. 2025;53(D1):D444–D456.', doi: '10.1093/nar/gkae1082' },
  liao2014: { topic: 'RNA-seq', short: 'Liao et al. 2014', full: 'Liao Y, Smyth GK, Shi W. featureCounts: an efficient general purpose program for assigning sequence reads to genomic features. Bioinformatics. 2014;30(7):923–930.', doi: '10.1093/bioinformatics/btt656' },
  love2014: { topic: 'RNA-seq', short: 'Love et al. 2014', full: 'Love MI, Huber W, Anders S. Moderated estimation of fold change and dispersion for RNA-seq data with DESeq2. Genome Biol. 2014;15(12):550.', doi: '10.1186/s13059-014-0550-8' },
  anders2010: { topic: 'RNA-seq', short: 'Anders & Huber 2010', full: 'Anders S, Huber W. Differential expression analysis for sequence count data. Genome Biol. 2010;11(10):R106.', doi: '10.1186/gb-2010-11-10-r106' },
  robinson2010: { topic: 'RNA-seq', short: 'Robinson & Oshlack 2010', full: 'Robinson MD, Oshlack A. A scaling normalization method for differential expression analysis of RNA-seq data. Genome Biol. 2010;11(3):R25.', doi: '10.1186/gb-2010-11-3-r25' },
  zhu2019: { topic: 'RNA-seq', short: 'Zhu et al. 2019', full: 'Zhu A, Ibrahim JG, Love MI. Heavy-tailed prior distributions for sequence count data: removing the noise and preserving large differences. Bioinformatics. 2019;35(12):2084–2092.', doi: '10.1093/bioinformatics/bty895' },
  benjamini1995: { topic: 'RNA-seq', short: 'Benjamini & Hochberg 1995', full: 'Benjamini Y, Hochberg Y. Controlling the false discovery rate: a practical and powerful approach to multiple testing. J R Stat Soc B. 1995;57(1):289–300.', doi: '10.1111/j.2517-6161.1995.tb02031.x' },
  mortazavi2008: { topic: 'RNA-seq', short: 'Mortazavi et al. 2008', full: 'Mortazavi A, Williams BA, McCue K, Schaeffer L, Wold B. Mapping and quantifying mammalian transcriptomes by RNA-Seq. Nat Methods. 2008;5(7):621–628.', doi: '10.1038/nmeth.1226' },
  wagner2012: { topic: 'RNA-seq', short: 'Wagner et al. 2012', full: 'Wagner GP, Kin K, Lynch VJ. Measurement of mRNA abundance using RNA-seq data: RPKM measure is inconsistent among samples. Theory Biosci. 2012;131(4):281–285.', doi: '10.1007/s12064-012-0162-3' },
  santalucia1998: { topic: 'Primers and codons', short: 'SantaLucia 1998', full: 'SantaLucia J Jr. A unified view of polymer, dumbbell, and oligonucleotide DNA nearest-neighbor thermodynamics. Proc Natl Acad Sci USA. 1998;95(4):1460–1465.', doi: '10.1073/pnas.95.4.1460' },
  untergasser2012: { topic: 'Primers and codons', short: 'Untergasser et al. 2012', full: 'Untergasser A, Cutcutache I, Koressaar T, Ye J, Faircloth BC, Remm M, Rozen SG. Primer3—new capabilities and interfaces. Nucleic Acids Res. 2012;40(15):e115.', doi: '10.1093/nar/gks596' },
  sharp1987: { topic: 'Primers and codons', short: 'Sharp & Li 1987', full: 'Sharp PM, Li WH. The codon adaptation index—a measure of directional synonymous codon usage bias, and its potential applications. Nucleic Acids Res. 1987;15(3):1281–1295.', doi: '10.1093/nar/15.3.1281' },
  wright1990: { topic: 'Primers and codons', short: 'Wright 1990', full: "Wright F. The 'effective number of codons' used in a gene. Gene. 1990;87(1):23–29.", doi: '10.1016/0378-1119(90)90491-9' },
  carver2012: { topic: 'Genome browsers', short: 'Carver et al. 2012', full: 'Carver T, Harris SR, Berriman M, Parkhill J, McQuillan JA. Artemis: an integrated platform for visualization and analysis of high-throughput sequence-based experimental data. Bioinformatics. 2012;28(4):464–469.', doi: '10.1093/bioinformatics/btr703' },
  uniprot2025: { topic: 'Databases', short: 'UniProt Consortium 2025', full: 'The UniProt Consortium. UniProt: the Universal Protein Knowledgebase in 2025. Nucleic Acids Res. 2025;53(D1):D609–D617.', doi: '10.1093/nar/gkae1010' },
  merops2018: { topic: 'Databases', short: 'Rawlings et al. 2018', full: 'Rawlings ND, Barrett AJ, Thomas PD, Huang X, Bateman A, Finn RD. The MEROPS database of proteolytic enzymes, their substrates and inhibitors in 2017 and a comparison with peptidases in the PANTHER database. Nucleic Acids Res. 2018;46(D1):D624–D632.', doi: '10.1093/nar/gkx1134' },
  tcdb2021: { topic: 'Databases', short: 'Saier et al. 2021', full: 'Saier MH, Reddy VS, Moreno-Hagelsieb G, Hendargo KJ, Zhang Y, Iddamsetty V, Lam KJK, Tian N, Russum S, Wang J, Medrano-Soto A. The Transporter Classification Database (TCDB): 2021 update. Nucleic Acids Res. 2021;49(D1):D461–D467.', doi: '10.1093/nar/gkaa1004' },
  vfdb2022: { topic: 'Databases', short: 'Liu et al. 2022', full: 'Liu B, Zheng D, Zhou S, Chen L, Yang J. VFDB 2022: a general classification scheme for bacterial virulence factors. Nucleic Acids Res. 2022;50(D1):D912–D917.', doi: '10.1093/nar/gkab1107' },
  card2023: { topic: 'Databases', short: 'Alcock et al. 2023', full: 'Alcock BP, Huynh W, Chalil R, et al. CARD 2023: expanded curation, support for machine learning, and resistome prediction at the Comprehensive Antibiotic Resistance Database. Nucleic Acids Res. 2023;51(D1):D690–D699.', doi: '10.1093/nar/gkac920' },
};

export const doiUrl = (key: string) => `https://doi.org/${REFS[key].doi}`;
/** a "References" block for the guide: one bullet per paper, with its link */
export const refList = (...keys: string[]) => keys.map((k) => `- ${REFS[k].full} {{${k}|doi:${REFS[k].doi}}}`).join('\n');
/** plain lines for files (Excel "Read me" sheets, GFF3 headers) */
export const refLines = (...keys: string[]) => keys.map((k) => `${REFS[k].full} https://doi.org/${REFS[k].doi}`);
/** the whole list grouped by subject, for the References page of the guide */
export function allReferences(): { heading: string; body: string }[] {
  const by = new Map<string, string[]>();
  for (const [k, r] of Object.entries(REFS)) by.set(r.topic, [...(by.get(r.topic) ?? []), k]);
  return [...by].map(([heading, keys]) => ({ heading, body: refList(...keys) }));
}
