# GBX 0.8.0 review

Scope covers the supplied source, brief, screenshots 01–17, synthetic example fixtures and the revised frontend logic. Scores describe the supplied 0.8.0. Validation status for the revised package is in the handoff.

## A. Overall impression

GBX makes a convincing case as a local teaching and exploration tool for bacterial genomes and RNA-seq, especially when students need to move from contig to gene to coverage and counts in a single session. The six-frame view and the link from plots and tables back to the locus are the most valuable parts to protect. The main scientific liability is that approximate, exploratory and inferential results use similarly confident visual language, while several important input assumptions are easy to miss. The interface would benefit most from a clearer workflow and more room for the current task.

## B. Scores

| Area | Score | Justification |
|---|---:|---|
| Scientific correctness | 3/5 | Count validation is documented on defined fixtures, but the built-in DE calibration, ambiguous mapping and variant edge cases need broader evidence. |
| Beginner usability | 3/5 | Contextual help lowers the entry barrier, while the original example jumps to inference and the main view exposes many controls at once. |
| Expert efficiency | 4/5 | Search, keyboard navigation and linked tables reduce repetitive work, with room for track presets and better provenance. |
| Educational value | 4/5 | Contextual explanations and a known-truth demo are strong; several explanations still need tighter claims and examples. |
| Visual design | 3/5 | Palette and typography are coherent; the competition for vertical and horizontal space is visible on the screenshots. |
| Completeness for intended use | 4/5 | Covers browsing, counts, QC, two-condition comparisons and curation. General experimental designs still require external tooling. |
| Trustworthiness | 3/5 | Documented comparisons establish useful reference points. Reproducible input checks and broader validation are needed to generalize them. |

## C. Ten recommendations in priority order

| # | Change | Why and who benefits | Effort | Impact |
|---:|---|---|:---:|:---:|
| 1 | Verify the alignment reference against the open assembly | Bioinformaticians need a per-BAM audit of reference name, length and optional digest. Put fallback and ambiguous mappings behind explicit confirmation. | M | High |
| 2 | Expose the exact DE run behind each result | Show sample membership, library, count filters, contrast, method, version, testability and FDR in one place. Export them as a consistent run record. The current patch binds results to the active settings and extends CSV provenance. | M | High |
| 3 | Benchmark built-in DE beyond log2FC correlation | Use actual contrasts and null simulations across sparse genes, depth shifts, dispersion, outliers and imbalance. Report FDP/power distributions across seeds and empirical p-value calibration. | L | High |
| 4 | Make Sample QC the entry into RNA-seq | Put sample status, matched references, library orientation and biological replicates above the DE action. The example now opens QC. | M | High |
| 5 | Focus the workspace around locus or analysis | Put sequence and details behind deliberate toggles, use track presets, keep table actions accessible and preserve the locus when expanding results. | M | High |
| 6 | Make VCF annotations allele-aware | Use per-allele AF/AD, verify REF, handle phase and spans conservatively and declare unsupported classes. The strict PASS filter is implemented in this patch. | L | High |
| 7 | Make editing auditable and reversible | Preserve annotated location syntax and record metadata, add undo/redo and a diff before saving. Curators need a reliable round trip. | L | High |
| 8 | Label detection and motif scores as candidate evidence | Publish scoring assumptions and controls, expose thresholds and show reproducibility across replicates. This is especially important when students select candidates for follow-up. | M | High |
| 9 | Make visual encodings self-contained | Label scale, strand and units beside each track and export plots with contrast, legend and parameter captions. | M | Medium |
| 10 | Verify the installer and the starter dataset together | Use CI jobs for every shipping platform, test from a clean profile and verify demo fixtures in install artifacts. Consider signing release builds. | M | High |

## D. Missing features

**Must have for a routine laboratory workflow**

- Per-sample mapping audit with explicit mismatch states, full count settings and condition membership.
- Exportable sample sheet, raw count matrix and analysis provenance that allow a colleague to reconstruct a comparison.
- A supported single-sample exploration path with a visible statement about biological replication, and a distinct confirmatory path for replicated data.
- Real-app smoke tests for the shipped example, session restoration and reading/writing a joined feature.
- Undo for annotation changes and a clear prompt when switching away from unsaved edits.

**Nice to have**

- A locus bookmark list and named visual presets for browsing, curation and RNA-seq review.
- Batch and paired designs through the R bridge, with rank and confounding checks before inference.
- A local coverage cache and an optional independent visualization mode for external tracks. Benchmark first on the lab's typical assemblies.
- Comparative/synteny view as a later module, after the day-to-day inspection and provenance flows are stable.

## E. Scientific and statistical concerns

| Area | Evidence and consequence | Proposed check or change |
|---|---|---|
| BAM reference | `bam.rs` accepts a name/accession match without checking length there. When that fails, a unique equal-length contig can be selected. An apparently successful import can assign coverage to the wrong assembly. | Require lengths to match. Use reference digests where available, expose every mapping and allow alias rules only with evidence or confirmation. Test same name/different length, same length/different contig and duplicate aliases. |
| Counts and strand | The brief's featureCounts agreement refers to specific comparison settings and datasets. Inference over overlapping, antisense-rich or sparse annotations can be ambiguous. | Ship the exact comparator flags, annotation derivation and tested boundary cases. Show the informative reads and orientation fractions and allow per-sample overrides. |
| Normalisation | The UI's CPM denominator is the sum of countable-feature assignments in that column. Coverage normalisation uses a different quantity. RPKM language also needs to reflect fragment counts in paired data. | Label the denominator in each panel and export. Keep descriptive quantities separate from raw count statistics, and explain compositional effects, for example when rRNA dominates. |
| Built-in DE | `de.rs` models dispersion with its own fitting and filtering rules. The brief's high log2FC correlation says little about p-value calibration. Its reported single benchmark has 15 false positives for GBX and 5 for DESeq2 against known truth. | Keep built-in runs labeled exploratory and recommend a replicated, prespecified design for inference. Validate many seeds, effect sizes and null designs. |
| Replication | `de.rs` can test when only one arm has multiple samples, whereas the GBX R bridge requires both arms to have at least two. The singleton arm has no within-arm replication. | Surface policy before the run. Consider making the 1-vs-many default descriptive. Confirm with independent biological replicates. Technical replicates should not increase biological n. |
| FDR and missing values | q-values, raw p-values, adjusted values absent because of filtering and outlier masks can be conflated. The bridge should explicitly preserve which shrinkage succeeded. | Report tested, filtered, all-zero and outlier states separately. Show the target and observed candidate count independently. Record shrinkage method and success in provenance. |
| Unannotated transcripts | Coverage bins, depth threshold and annotation masks detect candidate windows. Signal is affected by read length, RNA processing, coverage bleed and the available annotation. | Show sample-level support, matched strandedness, effective resolution and the full parameters. Validate boundaries using datasets with supporting evidence. |
| Operons and regulation | Distance, coverage, consensus and hairpin scores are interpretable screening heuristics. The brief reports limited accuracy evidence and species-general thresholds. | Show individual decision features and benchmark against curated references or orthogonal evidence. Treat near-start motifs as motifs and avoid calling them measured TSS. |
| Codon usage | Ribosomal proteins are a proxy reference. A length-dependent estimator such as ENC needs explicit low-information behavior; fallback to all genes changes the meaning of CAI. | Show the reference set and gene count on screen and in CSV. Add genetic-code, short-CDS, partial-CDS and sparse synonymous-family tests against an independent implementation. |
| ORF coding score | A score percentile is relative to the annotated set. Training and validation on the same genome with alternative-frame negatives can overstate performance on truly novel ORFs. | Hold out organisms or loci, stratify by GC/length and compare to independent coding annotations; show rank as a heuristic. |
| VCF ALT and effect | `tracks.rs` actually emits each sequence ALT, while the brief says first ALT only. AF and first-sample AD estimates are reused across ALT rows. Effect code picks a primary feature, excludes origin-crossing features and has no explicit REF check or `codon_start` handling for substitutions. | Fix allele indexing, audit sample/frequency provenance and verify REF before translation. Add overlapping, joined, partial, reverse and circular cases. Mark unsupported and ambiguous effects explicitly. |
| User tracks | Maximum aggregation is appropriate for exposing positive peaks but loses negative excursions when mixed with larger values. The user also needs to know how coordinates and missing intervals are represented. | Add max/min envelope or choice of aggregation, units and scale labels. Assert BED/WIG/VCF boundary conversions with golden fixtures. |
| GenBank editing | The writer reconstructs the header and writes a new COMMENT. Feature round-trip tests alone cannot establish preservation of references, comments, keywords, assembly metadata or taxonomy. For joined features, coordinate editing can flatten the location. | Preserve source metadata or surface the export losses. Require explicit conversion of compound locations, show the coordinate diff and verify a re-import. |
| PCA and correlation | QC uses log2 normalized counts and a variance-ranked subset. A zero-variance sample can be rendered as zero correlation because the denominator falls back to one. Group clustering is descriptive. | Display undefined correlation as missing, surface the transform and number of genes, and show sample labels with sufficient contrast. Compare against a PCA reference on regular and degenerate matrices. |
| Primers | Code uses exact 3′ 12-nt seed and bounded mismatch checks against the loaded genome. The search can be unavailable for large inputs and cannot validate experimental amplification efficiency. | Surface whether specificity was evaluated and report predicted competing products. Explain its reference scope and cross-check a fixture panel with Primer3 and independent in-silico PCR. |

DESeq2 reference for independent filtering, shrinkage, outlier behavior and contrasts: [Bioconductor vignette](https://bioconductor.org/packages/release/bioc/vignettes/DESeq2/inst/doc/DESeq2.html).

## F. Interface problems

| Screenshot | Issue and concrete improvement |
|---|---|
| 01 | Enabled and disabled workspace controls compete with first-run actions. Implemented an opening screen centered on import, example and workflow help. |
| 02 | Volcano and summary compete for height with the genome, reads and sequence. Expand the analysis panel by default when opened explicitly or persist the user's preferred split. |
| 03 | Details mix metadata, translation, expression and primers. Use collapsible sections with a pinned locus header. |
| 04 | Counts and units are easy to conflate. Pin identity columns; explain the denominator and keep exploratory fold change visually distinct from adjusted p-values. |
| 05 | The label reads as a discovery rather than a candidate. Show support per replicate and persistent coordinate/strand context. |
| 06 | Colored QC flags need a text or symbol equivalent and an explanation of the thresholds. Bring assignment and reference matching into the same row. |
| 07 | A narrow table can make record identity and numeric values compete. Pin the record column and export it with stable accession/version. |
| 08 | GC, GC skew, frame plots, bases and coverage compete at some zoom levels. Provide purpose-based presets and reveal bases/frame detail by zoom or explicit selection. |
| 09 | The Guide overlays the locus; keep the topic readable and restore focus to the originating control when dismissed. |
| 10 | A row z-score heatmap needs a persistent color scale, row definition and stated selection rule, especially in exports. |
| 11 | Distinguish motif matches from inferred transcription units. Use visible evidence columns and a summary of prediction parameters. |
| 12 | A circular renderer on a linear record can imply joined ends. Label topology and provide an appropriate linear rendering or a clear visual break. |
| 13 | Explain CAI reference and ENC reliability next to the table. Reserve the chart for comparison and the table for exact values. |
| 14 | Candidate selection and editing are close together. Show a proposed annotation diff, preserve the original compound location until explicit confirmation and provide undo. |
| 15 | Tooltip-only explanations leave track scales hard to compare. Put units and aggregation in sticky track headers and support a shared y scale with appropriate labels. |
| 16 | Protein effects and frequency can look definitive. Add tested/untested badges, show explicit PASS semantics and display alleles with their own frequencies. |
| 17 | A long ungrouped menu makes per-track toggles slow. Group as annotation, sequence, composition, RNA-seq and external tracks; add presets and keyboard navigation. |

`GBX_workspace_concept.png` illustrates a focused locus with a pinned coordinate header, compact condition list and QC visible below. It is a design reference with schematic values. Future design testing should use the same tasks at 960×600 and 1440×900, in both themes and with keyboard navigation.

## G. Comparison with adjacent tools

- **Artemis** sets the baseline for six-frame annotation inspection. GBX brings its RNA-seq teaching workflow and multi-contig navigation together in one local interface. Preserve keyboard locus operations and test complex annotation round trips before claiming parity. Avoid general claims about Artemis's multi-record behavior without a version, file and reproduction. [Artemis documentation](https://sanger-pathogens.github.io/Artemis/Artemis/)
- **IGV** is a useful reference for track controls and per-locus inspection of alignments. Borrow track resizing, clear auto versus shared scaling and smooth navigation. GBX's product rationale is the close link between bacterial annotation, RNA-seq counts and the teaching Guide. [IGV documentation](https://igv.org/doc/desktop/)
- **DESeq2 in R** is the relevant audit reference for tested contrasts. GBX reduces the work of getting from locus to expression pattern. R exposes richer designs and scripted provenance; GBX should export a sample sheet and the exact matrix used by its bridge. [DESeq2 vignette](https://bioconductor.org/packages/release/bioc/vignettes/DESeq2/inst/doc/DESeq2.html)

## H. Questions for the developer

1. Which workflow must a student complete in their first fifteen minutes, and what feedback should show that they interpreted it correctly?
2. Which exact GenBank and BAM combinations have caused reference-name or length mismatches in your lab?
3. Does the group use GBX's built-in results to select candidates, for manuscript inference, or both?
4. Which library types, genomes, read lengths and study designs represent the lab's expected workload?
5. How do you want to handle supported compound-location edits and unsaved changes when a user opens a new genome?
6. Can release CI store the full tested fixture and a release manifest with the Rust, Node, package and OS build versions?
7. Which validation datasets can be distributed with permissive terms so other labs can reproduce the benchmarks?

## I. Machine-readable review

```json
{
  "reviewer": "Codex (GPT-6)",
  "scores": {
    "scientific_correctness": 3,
    "beginner_usability": 3,
    "expert_efficiency": 4,
    "educational_value": 4,
    "visual_design": 3,
    "completeness": 4,
    "trustworthiness": 3
  },
  "recommendations": [
    {"title": "Audit BAM reference identity and length", "area": "science", "effort": "M", "impact": "high"},
    {"title": "Export a reproducible DE run record", "area": "science", "effort": "M", "impact": "high"},
    {"title": "Benchmark built-in DE across null and alternative designs", "area": "science", "effort": "L", "impact": "high"},
    {"title": "Put Sample QC before DE", "area": "education", "effort": "M", "impact": "high"},
    {"title": "Focus the locus and analysis workspace", "area": "ui", "effort": "M", "impact": "high"},
    {"title": "Make VCF effects allele-aware", "area": "science", "effort": "L", "impact": "high"},
    {"title": "Preserve and audit annotation edits", "area": "features", "effort": "L", "impact": "high"},
    {"title": "Show candidate evidence and limits", "area": "education", "effort": "M", "impact": "high"},
    {"title": "Label track scales and export settings", "area": "ui", "effort": "M", "impact": "medium"},
    {"title": "Smoke-test shipped installers and fixtures", "area": "distribution", "effort": "M", "impact": "high"}
  ],
  "must_have_missing": [
    "BAM reference audit and explicit mismatch states",
    "Reproducible run metadata and sample sheet",
    "Biological replication and testability guidance",
    "Installer smoke tests with the six demo samples",
    "Reversible annotation editing"
  ],
  "critical_issues": [
    "Reference matching can fall back to unique length and does not check length in the name-match branch",
    "Multiallelic VCF rows share the first ALT frequency",
    "Built-in DE requires broader calibration before confirmatory use",
    "GenBank header reconstruction can discard metadata",
    "Desktop build and end-to-end execution are pending"
  ]
}
```
