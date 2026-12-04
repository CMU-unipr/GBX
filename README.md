# GBX - Genome Browser X

A modern desktop genome browser for Windows, macOS and Linux, built as an everyday replacement for Artemis, with RNA-seq analysis built in. No Java or other runtime: it installs with a double click.

GBX is also meant to teach: every panel has a **?** button that explains what it is for, how to use it and how to read the results, written for people who are new to genomics and RNA-seq. The **Guide** (F1) collects all topics with a glossary, and **Try the example data** on the start screen opens a small genome with three control and three heat-shock samples so every function can be tried.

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
- Feature details with all qualifiers, protein (annotated or computed, with a warning when they differ), FASTA copy; feature table with filter, sort and CSV export.

### RNA-seq

- **Samples**: add indexed BAM files and give each a condition (guessed from the file name, e.g. `heat_1` → `heat`). One or several replicates per condition.
- **Coverage** per sample, coloured by condition, split by transcript strand for stranded libraries, normalised per million reads, with a shared scale; **individual reads** with mismatches, insertions and deletions.
- **Counts per gene identical to featureCounts** (verified with 0 differences on unstranded, forward and reverse libraries, single- and paired-end). Library type detected automatically.
- **Gene panel**: per-sample counts, CPM, TPM, RPKM/FPKM and antisense %, test statistics (base mean, log2FC ± SE, p, padj, dispersion).
- **Analysis menu** in the top bar collecting every analysis.
- **Gene expression** table in raw counts, CPM, TPM or RPKM, exploratory log2 fold change, adjusted p-value and **antisense %** for stranded libraries; export for DESeq2/edgeR.
- **Differential expression** with the built-in method or **DESeq2 run through R** when installed (with shrunken fold changes), and a **heatmap** of the top genes, plus a DESeq2-like built-in method (median-of-ratios size factors, shrunken dispersions, Wald test, Benjamini–Hochberg): a summary in words, an interactive **volcano plot** and **MA plot**, a ranked gene list. With one sample per condition only fold changes are shown, and the guide explains why. Validated against DESeq2 on simulated data: log2 fold change correlation 0.9998 and observed FDR within the nominal level.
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

- **qPCR primers** for a gene: nearest-neighbour Tm (SantaLucia 1998, same values as Biopython), GC, clamp, hairpins, dimers, 70–200 bp amplicons, **specificity checked on the whole genome**.
- **Figures**: the locus view as a high-resolution PNG; volcano, MA, PCA, correlation heatmap and gene expression charts as SVG (editable) or PNG.
- qPCR primers can also be designed inside any selected region.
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

## Development

Requirements: stable [Rust](https://rustup.rs) and Node.js 20 or later. On Linux, Tauri's system libraries (`libwebkit2gtk-4.1-dev` and similar).

```bash
npm install && npm --prefix ui install

npm run dev                      # desktop app with live reload
npm run build                    # installer for this system (target/release/bundle/)
npm run web -- testdata/example/example_genome.gbk --bam testdata/example/heat_1.bam   # browser, http://127.0.0.1:7878

cargo test -p locus-core         # engine tests, including expected featureCounts counts

python3 scripts/validate_counts.py genome.gbk out sample1.bam sample2.bam [--paired]   # compare with featureCounts
python3 scripts/simulate_rnaseq.py genome.gbk out --samples control:3,heat:3 [--paired]  # simulated RNA-seq
cargo run --release -p locus-core --example de_counts -- counts.tsv groups.txt gbx_de.tsv   # GBX test on a count matrix
Rscript scripts/deseq2_reference.R counts.tsv deseq2_de.tsv                                # DESeq2 on the same matrix
python3 scripts/compare_de.py                                                                # compare (paths in its header)
```

## Installers

`.github/workflows/release.yml` builds the installers on GitHub for Windows (.msi, .exe), macOS Apple Silicon and Intel (.dmg) and Linux (.AppImage, .deb) and attaches them to a draft release. It runs on a push to the `release` branch, on a `v*` tag, or from the *Actions* tab.

Builds are not signed: macOS and Windows show a warning the first time. On macOS: right-click the app → *Open*. On Windows: *More info* → *Run anyway*.

## License

MIT
