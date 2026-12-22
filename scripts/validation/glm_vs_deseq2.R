# Compares the GBX GLM with DESeq2 on simulated designs. Run from the repository root
# after `cargo build --release --example glm_counts`.
suppressPackageStartupMessages(library(DESeq2)); set.seed(7)
bin <- "target/release/examples/glm_counts"
simulate <- function(cond, batch, n = 3000, outliers = 0) {
  mu <- exp(rnorm(n, 5, 1.7)); disp <- (0.02 + 2/mu) * exp(rnorm(n, 0, .5))
  k <- length(unique(cond)); lfc <- matrix(0, n, k)
  for (c in seq_len(k)[-1]) { i <- sample(n, n*.15); lfc[i, c] <- rnorm(length(i), 0, 1.5) }
  be <- matrix(rnorm(n*length(unique(batch)), 0, .5), n); sf <- exp(rnorm(length(cond), 0, .3))
  m <- sapply(seq_along(cond), function(j) rnbinom(n, mu = mu*2^(lfc[,cond[j]+1] + if (max(batch)>0) be[,batch[j]+1] else 0)*sf[j], size = 1/disp))
  if (outliers) for (i in sample(n, outliers)) { j <- sample(length(cond), 1); m[i,j] <- m[i,j]*50 + 2000 }
  dimnames(m) <- list(paste0("g", 1:n), paste0("s", seq_along(cond))); storage.mode(m) <- "integer"
  list(m = m, null = lfc[,2] == 0)
}
check <- function(name, cond, batch, mode = "wald", outliers = 0) {
  s <- simulate(cond, batch, outliers = outliers); f <- tempfile(); o <- tempfile()
  write.table(data.frame(gene = rownames(s$m), s$m), f, sep = "\t", quote = FALSE, row.names = FALSE)
  system2(bin, c(f, paste(cond, collapse = ","), paste(batch, collapse = ","), o, mode))
  g <- read.delim(o); cd <- data.frame(c = factor(cond), b = factor(batch))
  full <- if (max(batch) > 0) ~ b + c else ~ c
  d <- DESeqDataSetFromMatrix(s$m, cd, full)
  if (mode == "lrt") { d <- DESeq(d, test = "LRT", reduced = if (max(batch) > 0) ~ b else ~ 1, quiet = TRUE); r <- results(d, name = "c_1_vs_0", alpha = .05)
  } else { d <- DESeq(d, quiet = TRUE, minReplicatesForReplace = Inf)
    th <- suppressWarnings(as.numeric(mode)); r <- results(d, name = "c_1_vs_0", alpha = .05, lfcThreshold = if (is.na(th)) 0 else th) }
  ok <- !is.na(g$p) & !is.na(r$pvalue); a <- which(g$q < .05); b <- which(r$padj < .05)
  cat(sprintf("%-30s LFC r=%.6f maxdiff=%.4f | SE r=%.5f | log p r=%.5f | disp r(log)=%.5f | sig GBX %d DESeq2 %d both %d | outliers %d/%d both %d%s\n", name,
    cor(g$lfc[ok], r$log2FoldChange[ok]), max(abs(g$lfc[ok] - r$log2FoldChange[ok])), cor(g$se[ok], r$lfcSE[ok]),
    cor(log10(pmax(g$p[ok],1e-300)), log10(pmax(r$pvalue[ok],1e-300))), cor(log(g$disp[ok]), log(dispersions(d)[ok])),
    length(a), length(b), length(intersect(a,b)), sum(is.na(g$p) & r$baseMean>0), sum(is.na(r$pvalue) & r$baseMean>0), sum(is.na(g$p) & is.na(r$pvalue) & r$baseMean>0),
    if (mode == "wald") sprintf(" | false discoveries GBX %.1f%% DESeq2 %.1f%%", 100*mean(s$null[a]), 100*mean(s$null[b])) else ""))
}
check("3 vs 3", rep(0:1, each=3), rep(0,6))
check("2 vs 2", rep(0:1, each=2), rep(0,4))
check("4 conditions x3", rep(0:3, each=3), rep(0,12))
check("paired, 4 donors", rep(0:1, each=4), rep(0:3,2))
check("3 conditions, 3 batches", rep(0:2, each=3), rep(0:2,3))
check("unbalanced 2 vs 5", c(0,0,rep(1,5)), rep(0,7))
check("LRT, 4 conditions", rep(0:3, each=3), rep(0,12), "lrt")
check("|log2FC| > 1", rep(0:1, each=4), rep(0,8), "1")
check("3 vs 3 with 60 outliers", rep(0:1, each=3), rep(0,6), outliers = 60)
