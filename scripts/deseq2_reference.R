# Reference DESeq2 run on a GBX count matrix (3 vs 3).
# Usage: Rscript deseq2_reference.R counts.tsv out.tsv
suppressMessages(library(DESeq2))
m <- as.matrix(read.delim(commandArgs(TRUE)[1], row.names=1, check.names=FALSE))
cd <- data.frame(cond=factor(c("ctrl","ctrl","ctrl","stress","stress","stress"), levels=c("ctrl","stress")))
dds <- DESeqDataSetFromMatrix(m, cd, ~cond)
dds <- DESeq(dds, quiet=TRUE)
res <- results(dds, alpha=0.1)
print(sizeFactors(dds))
out <- data.frame(gene=rownames(res), baseMean=res$baseMean, log2FC=res$log2FoldChange, lfcSE=res$lfcSE, pvalue=res$pvalue, padj=res$padj)
write.table(out, commandArgs(TRUE)[2], sep="\t", quote=FALSE, row.names=FALSE)
