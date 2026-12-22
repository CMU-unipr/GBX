# Shrunken fold changes of GBX against an independent fit in R of the same
# posterior (negative binomial likelihood, Cauchy prior; the apeglm model).
src <- readLines("scripts/validation/glm_vs_deseq2.R"); eval(parse(text = src[1:(grep("^check <-", src)[1] - 1)]))
cond <- rep(0:1, each = 3); s <- simulate(cond, rep(0, 6)); f <- tempfile(); o <- tempfile()
write.table(data.frame(gene = rownames(s$m), s$m), f, sep = "\t", quote = FALSE, row.names = FALSE)
system2(bin, c(f, paste(cond, collapse = ","), paste(rep(0, 6), collapse = ","), o)); g <- read.delim(o)
sf <- estimateSizeFactorsForMatrix(s$m); b <- g$lfc * log(2); v <- (g$se * log(2))^2; k <- !is.na(b) & !is.na(v) & abs(b) < 10
A <- uniroot(function(a) sum(((b^2 - v) / (2 * (a + v)^2))[k]) / sum((1 / (2 * (a + v)^2))[k]) - a, c(1e-6, 400))$root; S <- min(1, sqrt(A))
i <- sample(which(k), 400); r <- sapply(i, function(j) { nl <- function(p) -sum(dnbinom(s$m[j,], mu = sf * exp(p[1] + p[2] * cond), size = 1 / g$disp[j], log = TRUE)) + log1p((p[2] / S)^2)
  fits <- lapply(c(0, b[j]), function(x) optim(c(log(mean(s$m[j,] / sf)) - x / 2, x), nl, method = "BFGS", control = list(reltol = 1e-14))); fits[[which.min(sapply(fits, `[[`, "value"))]]$par[2] / log(2) })
cat(sprintf("prior scale %.3f, 400 genes: r=%.6f, largest difference %.4f\n", S, cor(r, g$shr[i]), max(abs(r - g$shr[i]))))
