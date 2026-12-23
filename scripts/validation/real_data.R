# GBX statistics against DESeq2 on a real count matrix.
#   Rscript scripts/validation/real_data.R COUNTS.tsv CONDITIONS(comma separated, one per column) [OUT.tsv]
# COUNTS.tsv: gene, then one column of raw counts per sample (as written by the count_bam example).
# Every pair of conditions is tested with all the samples in the model, by GBX
# (cargo build --release -p locus-core --example glm_counts) and by DESeq2 with its defaults.
suppressPackageStartupMessages(library(DESeq2))
a <- commandArgs(TRUE); bin <- "target/release/examples/glm_counts"
m <- as.matrix(read.delim(a[1], row.names = 1, check.names = FALSE)); storage.mode(m) <- "integer"
cond <- strsplit(a[2], ",")[[1]]; stopifnot(length(cond) == ncol(m)); lev <- unique(cond)
rows <- list()
run <- function(ref, cmp, mode = "wald") {
  ord <- c(ref, cmp, setdiff(lev, c(ref, cmp))); idx <- match(cond, ord) - 1
  f <- tempfile(); o <- tempfile()
  write.table(data.frame(gene = rownames(m), m, check.names = FALSE), f, sep = "\t", quote = FALSE, row.names = FALSE)
  system2(bin, c(f, paste(idx, collapse = ","), paste(rep(0, ncol(m)), collapse = ","), o, mode), stderr = FALSE)
  g <- read.delim(o)
  d <- DESeqDataSetFromMatrix(m, data.frame(c = factor(idx)), ~ c)
  d <- if (mode == "lrt") DESeq(d, test = "LRT", reduced = ~ 1, quiet = TRUE) else DESeq(d, quiet = TRUE)
  r <- results(d, name = "c_1_vs_0", alpha = 0.05)
  ok <- !is.na(g$p) & !is.na(r$pvalue) & r$baseMean > 0
  A <- which(g$q < 0.05); B <- which(r$padj < 0.05)
  data.frame(comparison = if (mode == "lrt") "any difference (LRT)" else paste(cmp, "vs", ref), genes = sum(ok),
    lfc_r = cor(g$lfc[ok], r$log2FoldChange[ok]), lfc_maxdiff = max(abs(g$lfc[ok] - r$log2FoldChange[ok])),
    logp_r = cor(log10(pmax(g$p[ok], 1e-300)), log10(pmax(r$pvalue[ok], 1e-300))),
    sig_gbx = length(A), sig_deseq2 = length(B), sig_both = length(intersect(A, B)),
    outlier_gbx = sum(is.na(g$p) & r$baseMean > 0), outlier_deseq2 = sum(is.na(r$pvalue) & r$baseMean > 0))
}
for (i in seq_along(lev)) for (j in seq_len(i - 1)) rows[[length(rows) + 1]] <- run(lev[j], lev[i])
if (length(lev) > 2) rows[[length(rows) + 1]] <- run(lev[1], lev[2], "lrt")
t <- do.call(rbind, rows)
cat(sprintf("DESeq2 %s, %d samples, %d genes\n", packageVersion("DESeq2"), ncol(m), nrow(m)))
print(format(t, digits = 6), row.names = FALSE)
if (length(a) > 2) write.table(t, a[3], sep = "\t", quote = FALSE, row.names = FALSE)
