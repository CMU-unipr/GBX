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

What to expect: 11 genes were simulated as changed (log2 fold change of
±1.5 to ±3). With three replicates GBX calls 9 of them at padj < 0.05;
the two it misses are weakly expressed, so their few reads are mixed with
background reads and their fold change looks smaller than it is. Two
plasmid genes are also called with small fold changes: in real data, too,
a few "significant" genes with tiny changes are expected. This is why the
results show both padj and the size of the change.

Generated with:
  scripts/simulate_rnaseq.py example_genome.gbk OUT --reads 50000 \
      --samples control:3,heat:3 --seed 5
