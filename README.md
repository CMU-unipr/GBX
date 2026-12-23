# GBX - Genome Browser X

A modern desktop genome browser for Windows, macOS and Linux, built as an everyday replacement for Artemis, with RNA-seq analysis built in. No Java or other runtime: it installs with a double click.

GBX is also meant to teach: every panel has a **?** button that explains what it is for, how to use it and how to read the results, written for people who are new to genomics and RNA-seq. The **Guide** (F1) collects all topics with a glossary, and **Try the example data** on the start screen opens a small genome with three control and three heat-shock samples so every function can be tried.

## Download and install

Latest version (links that always point to the newest release):

| System | File |
| --- | --- |
| Windows | [GBX_windows_x64-setup.exe](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_windows_x64-setup.exe) (or [.msi](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_windows_x64.msi)) |
| macOS, Apple chip (M1–M4) | [GBX_macos_apple_silicon.dmg](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_macos_apple_silicon.dmg) |
| macOS, Intel | [GBX_macos_intel.dmg](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_macos_intel.dmg) |
| Linux, Debian/Ubuntu 22.04+ | [GBX_linux_amd64.deb](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_linux_amd64.deb) — `sudo apt install ./GBX_linux_amd64.deb` |
| Linux, Fedora | [GBX_linux_x86_64.rpm](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_linux_x86_64.rpm) |
| Linux, any distribution | [GBX_linux_amd64.AppImage](https://github.com/CMU-unipr/GBX/releases/latest/download/GBX_linux_amd64.AppImage) (needs libfuse2) |

The installers are not signed by a registered developer. On macOS, if the app
is reported as damaged or cannot be opened, run
`xattr -dr com.apple.quarantine /Applications/GBX.app` or use System Settings →
Privacy & Security → Open Anyway. On Windows choose "More info" → "Run anyway".

## What it does

### Genome

- Opens **multi-record GenBank** files in full (every contig, not only the first, as NCBI assemblies need), EMBL, GFF3 (also with `##FASTA`) and FASTA, also gzip-compressed.
- **Search across all contigs** by gene, locus_tag, old_locus_tag, product, protein_id or note; go to a position with `contig:1,000-2,000` or `1000..2000`.
- Locus view with smooth zoom from the whole contig to single bases: ruler, GC content, genes on both strands, joins, pseudogenes, features crossing the origin of circular plasmids. Gene labels show the **locus tag, gene name or product** (Settings).
- **Artemis-style frame view**: each CDS is drawn on the row of its reading frame (+1…−3) over the stop/ATG codon barcode, so ORFs and frameshifts (e.g. prfB) stand out.
- **Sequence pane** (like the lower panel of Artemis): six-frame translation, both strands and the genes for a short window, always visible under the main view and moved by clicking a gene or a position.
- **Tracks menu**: show or hide GC content, **GC skew**, the Artemis **GC frame plot** (GC at codon position 3 per frame), reading frames, bases, the sequence pane and every RNA-seq sample. Genes sit in one row per strand next to the DNA; other features further out.
- **Contig table**: length, GC (unusual values flagged), genes, CDS, RNAs, pseudogenes and mean RNA-seq depth per sample for every contig; previous/next contig with PageUp/PageDown.
- Region selection (Shift+drag): length, GC, copy sequence or reverse complement, translation in any frame.
- Feature details with all qualifiers, protein (annotated or computed, with a warning when they differ), FASTA copy.
- **Gene list** under the genome view, as in Artemis: one gene per row with locus tag, gene name and product, following the view; filter, sort, CSV export. Select one or many genes (Ctrl/⌘-click, Shift-click, Ctrl/⌘+A, also in the view) and right-click to save or copy a **nucleotide or protein multi-FASTA** (validated against Biopython).
- RNA-seq coverage tracks fold into one header row to give the space back to the genes.
- Tick boxes in the gene list; **select genes from a pasted list or a file of locus tags**; save an **Excel table** of the selected genes with their DNA and protein sequences; **qPCR primers for many genes at once**.
- **Similar sequences**: a BLAST-like search (blastp and blastn) built into GBX, offline, against the open genomes — validated against NCBI BLAST+ (same best hit for all 161 E. coli proteins with a Salmonella hit; ~95 % of BLAST's hits).
- **Search the genes in your own database**: every gene against a multi-FASTA file of yours (proteins or DNA), offline; best hit per gene above your E-value (default 1e-30), identity and coverage thresholds; Excel (best hits, all hits, genes without hit, settings) and BLAST tabular (outfmt 6). Against another open genome it marks reciprocal best hits (shared and unique genes).
- **Export** window: all genes, all CDS, all proteins, regions between genes, regions before each gene (e.g. 300 bp), gene table (Excel), GenBank, GFF3, and a **genome report (PDF)** with size, GC, N50, genes by type, coding density, codon use and a map.
- **Transcription units from RNA-seq**: genes transcribed together and approximate 5′/3′ UTRs read from coverage, drawn in the view, with one Excel workbook (units, operons, promoters, ribosome binding sites, terminators) and GFF3.
- **Databases page**: your FASTA files plus public databases (Swiss-Prot, MEROPS, TCDB, VFDB, CARD) with licence, citation and official download site; GBX never bundles or downloads them.
- **RNA-seq outputs**: heatmap of the selected genes across all samples; one Excel workbook with raw, DESeq2-normalised, TMM, CPM, TPM and RPKM values.
- **Motif search from known sites**: paste aligned binding sites of a regulator, GBX builds a position weight matrix and scores the whole genome; promoters found at RNA-seq transcript starts are flagged.
- **Domains of many genes**: stored InterPro results for the selected genes in one Excel file (only protein fingerprints are sent).
- Panels grouped in four sets (Genes, RNA-seq, Sequence, Compare & notes); database hits shown in the gene list and under the genes in the view.
- **Undo / redo** of annotation changes (Ctrl+Z, Ctrl+Y); select a region by typing its coordinates to get its sequence and primers.
- **Several genomes open at once**, one tab each.

### RNA-seq

- **Samples**: add indexed BAM files and give each a condition (guessed from the file name, e.g. `heat_1` → `heat`). One or several replicates per condition.
- **Coverage** per sample, coloured by condition, split by transcript strand for stranded libraries, normalised per million reads, with a shared scale; **individual reads** with mismatches, insertions and deletions.
- **Counts per gene identical to featureCounts** (verified with 0 differences on unstranded, forward and reverse libraries, single- and paired-end). Library type detected automatically.
- **Gene panel**: per-sample counts, CPM, TPM, RPKM/FPKM and antisense %, test statistics (base mean, log2FC ± SE, p, padj, dispersion).
- **Analysis menu** in the top bar collecting every analysis.
- **Gene expression** table in raw counts, CPM, TPM, RPKM/FPKM, DESeq2-normalised counts or CPM with TMM (edgeR), exploratory log2 fold change, adjusted p-value and **antisense %** for stranded libraries; export for DESeq2/edgeR.
- **Differential expression** with a built-in negative-binomial GLM that follows the published DESeq2 procedure, or with **DESeq2 run through R**: any number of conditions and replicates, **batches and paired samples**, two conditions, **any condition (likelihood-ratio test)** or **all pairs at once**, test against a minimum fold change, outlier samples, shrunken fold changes. Volcano, MA, heatmap and diagnostic plots, Excel tables and a **PDF report**. On nine simulated designs it matches DESeq2 1.42 (fold changes and p-values correlate 0.9999 or more). With one sample per condition only fold changes are shown, and the guide explains why.
- **Unannotated transcripts**: regions transcribed outside the annotation (candidate small RNAs, antisense RNAs, long 5′/3′ UTRs), with an automatic threshold from the background, depth per condition, longest ORF and context; marked in the view and exported as GFF3, BED or CSV. On the bundled example it finds 5 of the 6 hidden transcripts.
- **One coverage track per condition** (mean of replicates) for clearer views.
- **Operons & regulation**: operons predicted from intergenic distance and, with stranded RNA-seq, from coverage across the gaps; σ70 promoters (−35/−10 boxes), Shine–Dalgarno ribosome binding sites, rho-independent terminators (hairpin + U-tract); all drawn in the view and exported as GFF3; IUPAC motif search with mismatches on both strands.
- **Sample QC**: assigned, ambiguous, intergenic, rRNA and multi-mapping shares and strandedness with traffic lights and explanations; **PCA** and **correlation heatmap** with an automatic interpretation (do replicates cluster?).

### Sequence analysis

- **Codon usage**: RSCU, codon adaptation index (CAI, ribosomal proteins as reference when annotated), effective number of codons (ENC), GC3, genes with atypical codon usage.
- **ORFs missing from the annotation**, ranked by a coding score (codon usage of the annotated genes vs base composition) shown as a percentile of the annotated genes, with the score's accuracy (AUC) on the open genome, RBS, GC3 and RNA-seq depth.
- **Circular genome map** with genes by strand, GC content and GC skew, exportable as SVG/PNG.

### Your own data

- **Tracks from other tools**: BED regions (peaks, TSS, predictions), bedGraph/WIG signals (ChIP-seq, Term-seq, Ribo-seq) and VCF variants, plain or gzipped, drawn under the genes; sequence names matched by record name or accession with or without version.
- **Variant effects** from a VCF (Snippy, breseq, bcftools…): synonymous, missense, nonsense, frameshift, in-frame indel, start lost/changed, stop lost, upstream (≤300 bp before a gene), with protein changes such as p.Glu70Lys; checked against Biopython on a real genome. Filterable table with CSV export.

### Annotation

- **Add, edit and delete features** (from any selected region, prefilled from ORF, transcript and regulation tables) and **save the annotation as GenBank**; the writer is checked by round trips of real GenBank files.

### Tools

- **Primers** for qPCR, TaqMan (with probe), PCR inside a gene or PCR of the whole gene: nearest-neighbour Tm (SantaLucia 1998) at your own salt conditions, ΔG and Tm of **hairpins and dimers** with their drawing, annealing temperature, and **every product on the whole genome** with its mismatches. **Check primers you already have** in the same way. Excel and PDF.
- From a gene: **NCBI BLAST** (blastp, tblastn, blastn, blastx) in the browser with the sequence already written, **protein domains** from InterPro and Pfam, and a **PDF sheet** with position, neighbours, expression, primers, domains and sequences. Nothing is sent online until you press one of these buttons.
- **Figures**: the locus view as a high-resolution PNG; volcano, MA, PCA, correlation heatmap and gene expression charts as SVG (editable) or PNG.
- Primers can also be designed inside any selected region.
- **Projects** (`.gbx`, Ctrl/Cmd+S): genome, BAM files, names, conditions, settings and position.

Shortcuts: `Ctrl/Cmd+O` open · `/` search · `←` `→` move · `+` `−` zoom · `0` whole contig · `[` `]` previous/next gene · `PageUp` `PageDown` previous/next contig · `Alt+←/→` history · `F1` guide · `Esc` clear.

## Structure

```
crates/locus-core   Rust engine: parsers, index, search, translation, BAM, counting, DE, primers, API
crates/locus-dev    development server: the same interface in a normal browser
src-tauri           desktop app (Tauri 2)
ui                  interface (Svelte 5 + TypeScript, canvas drawing); ui/src/lib/help.ts holds the guide
scripts             test data generators and validation against featureCounts and DESeq2
testdata            test files; testdata/example is the example bundled with the app
```

The interface talks to the engine through a single command (`api_call` in Tauri, `POST /api/<command>` in the development server), so everything can be tried without building the desktop app.

## Regulatory evidence by locus

Open **Analysis → Operons & regulation → Locus evidence** or use
**Regulation** in the feature details sidebar. The panel combines GBX's
candidate calls for promoters, ribosome binding sites, terminators and
operons with observations imported for the current assembly. Use the
scope and evidence filters to inspect one locus or the whole assembly.
An observation is only as reliable as its source and coordinate mapping.
Promoter boxes and translation-start spacing are displayed separately.

To try the workflow, open the example assembly, then import
`testdata/example/regulatory_evidence_demo.tsv` from the panel. This fixture
contains illustrative sites and scores. The template accepts exact record
names or unambiguous accessions, matching contig length and 1-based
inclusive coordinates. TSS rows require a single position and strand.
Each row has a status, method and source. Optional fields carry a factor
name, score, p-value and q-value from the input. GBX displays imported
statistics as supplied. A site or peak does not assign a target or
indicate whether a factor is an activator or repressor.

**Show as track** creates a BED snapshot of the imported data on the
existing Tracks system. Save the original TSV to reopen the evidence
after switching genomes. A BED export preserves coordinates and a
display label. Use TSV as the full-fidelity interchange format.

## Workspace and appearance

Use **Bookmarks** to pin the visible range or the current selection. Save
the .gbx project to keep bookmarks and restore them with the same assembly.
Under **Tracks**, switch between Browse, Sequence, RNA-seq and Regulation
presets. **Undo preset** restores the previous track layout. Presets do
not change library orientation, hidden samples, imported tracks or analysis
settings. The analysis pane can be resized with a pointer or by focusing
its separator and pressing Up, Down, Home or End.

**Analysis** opens a searchable list of tools with Ctrl/⌘+K. Use
**Focus** to expand the main genome browser and **Restore panels** to
return to the previous panel layout. **Compare loci** places two
bookmarked or captured windows from the open assembly on the same
base-pair scale. It displays annotation segments, strand and local GC,
and exports the returned annotations as TSV. It is a visual comparison
of coordinates and annotations.

**Sample QC → BAM reference audit** lists the BAM references, resolved
contigs, lengths and matching outcomes. Matching uses case-sensitive
names or accessions plus length. Unversioned aliases must be unique.
Ambiguous, length-mismatched and duplicate mappings are excluded.
A name and length match does not establish sequence identity. Check
the mapping results before interpreting RNA-seq.

Imported regulatory evidence now restores from the .gbx project. Save
the original TSV to share or transfer it to another project.

**Settings → Appearance** switches between **Classic** (the default) and
**Manga**, an optional fun mode with comic colours, light and dark. Every
analysis, button and export is identical in the two modes; the choice is
a preference of the computer and is not stored in projects. In Manga mode
an illustration appears on the welcome screen, the project overview and
some empty panels, and **Stand banter** adds short jokes (Italian or
English); both can be switched off separately. The artwork never appears
in saved images or exports.

**Settings → Interface size** (or Ctrl/⌘ + and −) scales text, buttons and
plots. *Automatic* enlarges the interface 1.5× on 4K screens used at 100%
system scaling and leaves Full HD and already-scaled screens unchanged.

The default Manga illustration is GBX's own mascot, a detective bacterium
drawn in SVG. An optional pack of JoJo-themed pictures can be placed in
`ui/src/assets/manga/` for local builds (see the LEGGIMI.txt there): it
portrays third-party characters, so it is excluded from the repository
and from the official installers.

### Locus notebook and session provenance

Use **Note at locus** from the detail sidebar, or open **Analysis → Locus
notebook**. Notes attach to the chosen selection, feature or visible
window. Add tags and workflow status, filter and export TSV. Save the
.gbx project to persist notes. Drafts remain available while switching
panels, and must be recorded before they are included in a saved project.

A .gbx project also restores file-backed tracks and their visibility,
regulatory evidence and the selected DE engine. Text-uploaded and
generated tracks are session-bound. Recreate a regulatory evidence BED
track from the evidence saved in the project. GenBank annotation edits
use **Save annotation (GenBank)** separately.

**Analysis → Export session provenance** writes a local JSON manifest
with reference identifiers, BAM audit results, requested and resolved
library settings, the current DE contrast and track inventory. It uses
file basenames and keeps notebook text in the project. Use analysis
exports for result matrices and count tables.

### Project overview

**Overview** gives quick access to sample quality, regulatory evidence,
project saving, recent bookmarks and notes marked for follow-up. In
Manga with Stand banter enabled it is called **Case Board** (same content). The Stand
dialogue has separate Italian and English settings. The command palette
shows recent tools first and recognizes selected Italian aliases.

Use **Notebook → Share filtered JSON** to exchange a subset of notes.
**Import notebook JSON** checks contig names, accessions and lengths
against the open assembly. Imports add valid notes, skip existing IDs
and report conflicts without overwriting local edits. These reference
fields are compatibility checks, rather than sequence checksums.

Under **Samples → Sample sheet**, export a JSON containing BAM basenames,
display names and conditions. Import shows a preview. **Apply labels**
validates filenames against the loaded BAMs and updates their metadata
as one batch. Ambiguous basenames must be resolved first. Save the
project to keep the new labels. Use **Copy locus coordinates** in the
command palette for a 1-based inclusive interval.

## Development

The sample workflow opens Sample QC after loading the example genome and six
simulated RNA-seq BAMs. Use **Analysis → Differential expression** after checking
the sample status and conditions. When the example BAMs are missing, GBX opens
the example genome and explains that the RNA-seq walkthrough requires them.


Requirements: stable [Rust](https://rustup.rs) and Node.js 22.12 or later (22 LTS recommended). On Linux, Tauri's system libraries (`libwebkit2gtk-4.1-dev` and similar).

```bash
npm ci && npm ci --prefix ui

npm run dev                      # desktop app with live reload
npm run build                    # installer for this system (target/release/bundle/)
npm run web -- testdata/example/example_genome.gbk --bam testdata/example/heat_1.bam   # browser, http://127.0.0.1:7878

cargo test -p locus-core         # engine tests, including expected featureCounts counts

python3 scripts/validate_counts.py genome.gbk out sample1.bam sample2.bam [--paired]   # compare with featureCounts
python3 scripts/simulate_rnaseq.py genome.gbk out --samples control:3,heat:3 [--paired]  # simulated RNA-seq
cargo build --release -p locus-core --example glm_counts
Rscript scripts/validation/glm_vs_deseq2.R          # GBX statistics against DESeq2 on nine simulated designs
scripts/validation/real_data.sh WORKDIR NC_000913.gb    # real published E. coli data: counts against featureCounts, statistics against DESeq2
Rscript scripts/validation/shrinkage_vs_optim.R     # shrunken fold changes against an independent fit in R
cargo build --release -p locus-core --example structures
python3 scripts/validation/structures_vs_primer3.py  # hairpins and dimers against Primer3
```

## Installers

`.github/workflows/release.yml` builds the installers on GitHub for Windows (.msi, .exe), macOS Apple Silicon and Intel (.dmg) and Linux (.AppImage, .deb) and attaches them to a draft release. It runs on a push to the `release` branch, on a `v*` tag, or from the *Actions* tab.

Builds are not signed: macOS and Windows show a warning the first time. On macOS: right-click the app → *Open*. On Windows: *More info* → *Run anyway*.

## License

MIT

## How to cite

If GBX helped your work, please cite it (an article is in preparation):

> Milani C *et al.* GBX: an offline desktop workbench for curating bacterial genomes and exploring RNA-seq data. https://github.com/CMU-unipr/GBX

GitHub's **Cite this repository** button (from `CITATION.cff`) gives other formats. Please also cite the methods GBX reimplements when you report their results: featureCounts, DESeq2, BLAST and SantaLucia (1998) for primer melting temperatures.

## Testing

- Rust engine: `cargo test -p locus-core -p locus-dev`
- Interface logic (Node): `node review/test-*.mjs`
- Demo data: `python3 review/verify-demo-bam.py`
- Whole interface in a browser (Playwright, 25 steps covering every panel,
  exports, project save/reopen and interface size):
  start `locus-dev` with the example data as described in
  `scripts/e2e/gbx_e2e.py`, then run `python3 scripts/e2e/gbx_e2e.py --size 2560x1440`.

