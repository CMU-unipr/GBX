GBX example data (simulated, for learning)

example_genome.gbk     A synthetic bacterial assembly in GenBank format with
                       4 records: a circular chromosome, a circular plasmid
                       and two linear contigs. Genes, rRNA, tRNA, a
                       pseudogene, a frameshifted CDS (prfB) and a CDS that
                       crosses the origin of the plasmid are included.
control_1..3.bam       RNA-seq reads (single-end, 100 nt, stranded "reverse"
heat_1..3.bam          library like dUTP/TruSeq) for two conditions with three
                       replicates each, aligned to example_genome.gbk.
simulated_true_fold_changes.tsv
                       The log2 fold changes (heat vs control) used to
                       simulate the reads, so you can check what GBX finds.

simulated_unannotated_transcripts.tsv
                       Six transcripts that are NOT in the annotation (four
                       small intergenic RNAs, two antisense RNAs), to try
                       the "Unannotated transcripts" tab.

example_variants.vcf   Nine mutations of a hypothetical mutant strain (missense,
                       frameshift, in-frame deletion, start codon change,
                       upstream...) to try the Variants tab.
example_regions.bed    The six hidden transcripts as a BED file.
example_signal.bedgraph
                       A synthetic ChIP-seq-like signal with peaks upstream
                       of some genes. Drag these three files onto GBX after
                       opening example_genome.gbk (scripts/make_example_tracks.py).

What to expect: 11 genes were simulated as changed (log2 fold change of
±1.5 to ±3). With three replicates GBX calls 9 of them at padj < 0.05 and
no false positives; the two it misses are weakly expressed, so their few
reads are mixed with background reads and their fold change looks smaller
than it is. The "Unannotated transcripts" tab finds 5 of the 6 hidden
transcripts (the sixth, 84 bp, is shorter than the 100 bp minimum) and
one more real signal: antisense reads of a very highly expressed gene.

Generated with:
  scripts/simulate_rnaseq.py example_genome.gbk OUT --reads 50000 \
      --samples control:3,heat:3 --seed 5 --novel 6
