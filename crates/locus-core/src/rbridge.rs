//! Run DESeq2 through an R installation, when one is available.
//!
//! GBX writes the count matrix to a temporary folder, runs a short R script
//! with `Rscript`, and reads the results back. Nothing is installed: if R or
//! DESeq2 are missing the user is told how to install them.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RStatus {
    pub rscript: Option<String>,
    pub r_version: Option<String>,
    pub deseq2: Option<String>,
    pub apeglm: bool,
    pub message: String,
}

/// Rscript on PATH or in the usual install folders.
pub fn find_rscript() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "Rscript.exe" } else { "Rscript" };
    if let Some(paths) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&paths) {
            let p = d.join(exe);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let mut cands: Vec<PathBuf> = vec![
        "/usr/local/bin/Rscript".into(),
        "/opt/homebrew/bin/Rscript".into(),
        "/usr/bin/Rscript".into(),
        "/Library/Frameworks/R.framework/Resources/bin/Rscript".into(),
    ];
    if cfg!(windows) {
        for base in ["C:\\Program Files\\R", "C:\\Program Files (x86)\\R"] {
            if let Ok(rd) = std::fs::read_dir(base) {
                let mut vers: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
                vers.sort();
                for v in vers.into_iter().rev() {
                    cands.push(v.join("bin").join("Rscript.exe"));
                }
            }
        }
        if let Some(home) = std::env::var_os("LOCALAPPDATA") {
            let base = Path::new(&home).join("Programs").join("R");
            if let Ok(rd) = std::fs::read_dir(&base) {
                for e in rd.flatten() {
                    cands.push(e.path().join("bin").join("Rscript.exe"));
                }
            }
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

fn run_r(rscript: &Path, args: &[&str]) -> Result<std::process::Output, String> {
    let mut cmd = Command::new(rscript);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // no console window
    }
    cmd.output().map_err(|e| format!("cannot run R: {e}"))
}

pub fn status() -> RStatus {
    let Some(r) = find_rscript() else {
        return RStatus {
            rscript: None,
            r_version: None,
            deseq2: None,
            apeglm: false,
            message: "R was not found. Install R from https://cran.r-project.org, then DESeq2 (see the guide).".into(),
        };
    };
    let code = "cat(R.version$major, '.', R.version$minor, '\\n', sep=''); \
                cat(if (requireNamespace('DESeq2', quietly=TRUE)) as.character(packageVersion('DESeq2')) else 'none', '\\n'); \
                cat(requireNamespace('apeglm', quietly=TRUE), '\\n')";
    match run_r(&r, &["--vanilla", "-e", code]) {
        Ok(out) => {
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            let mut lines = text.lines().map(|l| l.trim());
            let rv = lines.next().map(|s| s.to_string());
            let de = lines.next().filter(|s| *s != "none" && !s.is_empty()).map(|s| s.to_string());
            let ape = lines.next() == Some("TRUE");
            let message = match &de {
                Some(v) => format!("DESeq2 {v} found in R {}", rv.clone().unwrap_or_default()),
                None => "R was found but DESeq2 is not installed. In R run: install.packages(\"BiocManager\"); BiocManager::install(\"DESeq2\")".into(),
            };
            RStatus { rscript: Some(r.display().to_string()), r_version: rv, deseq2: de, apeglm: ape, message }
        }
        Err(e) => RStatus { rscript: Some(r.display().to_string()), r_version: None, deseq2: None, apeglm: false, message: e },
    }
}

const SCRIPT: &str = r#"
args <- commandArgs(trailingOnly = TRUE)
suppressPackageStartupMessages(library(DESeq2))
counts <- as.matrix(read.delim(args[1], row.names = 1, check.names = FALSE))
info <- read.delim(args[2])
alpha <- as.numeric(args[4]); lfc <- as.numeric(args[6]); lrt <- args[7] == "lrt"
cd <- data.frame(condition = factor(info$condition), batch = factor(info$batch), row.names = colnames(counts))
batch <- nlevels(cd$batch) > 1
dds <- DESeqDataSetFromMatrix(counts, cd, if (batch) ~ batch + condition else ~ condition)
dds <- if (lrt) DESeq(dds, test = "LRT", reduced = if (batch) ~ batch else ~ 1, quiet = TRUE) else DESeq(dds, quiet = TRUE)
res <- if (lrt) results(dds, name = "condition_1_vs_0", alpha = alpha) else results(dds, name = "condition_1_vs_0", alpha = alpha, lfcThreshold = lfc)
shr <- tryCatch({
  if (requireNamespace("apeglm", quietly = TRUE)) lfcShrink(dds, coef = "condition_1_vs_0", type = "apeglm", quiet = TRUE)$log2FoldChange
  else lfcShrink(dds, coef = "condition_1_vs_0", type = "normal", quiet = TRUE)$log2FoldChange
}, error = function(e) rep(NA, nrow(res)))
mc <- mcols(dds)
out <- data.frame(row = seq_len(nrow(res)) - 1, baseMean = res$baseMean, log2FoldChange = res$log2FoldChange,
                  lfcSE = res$lfcSE, stat = res$stat, pvalue = res$pvalue, padj = res$padj,
                  dispersion = dispersions(dds), shrunkLFC = shr, dispGene = mc$dispGeneEst, dispTrend = mc$dispFit)
write.table(out, args[3], sep = "\t", quote = FALSE, row.names = FALSE, na = "NA")
th <- metadata(res)$filterThreshold
writeLines(c(as.character(packageVersion("DESeq2")), paste(sizeFactors(dds), collapse = "\t"),
             if (requireNamespace("apeglm", quietly = TRUE)) "apeglm" else "normal", if (is.null(th)) "0" else as.character(th), ncol(counts) - ncol(model.matrix(design(dds), cd))), args[5])
"#;

/// Run the same design as the built-in method with DESeq2 in R.
pub fn deseq2(d: &crate::glm::Design) -> Result<Value, String> {
    let counts = d.counts;
    let r = find_rscript().ok_or("R was not found. Install R from https://cran.r-project.org and DESeq2, or use the built-in method.")?;
    if counts.is_empty() || d.cond.iter().filter(|&&c| c == 0).count() < 2 || d.cond.iter().filter(|&&c| c == 1).count() < 2 {
        return Err("DESeq2 needs at least two samples in each condition".into());
    }
    let n = counts[0].len();
    let dir = std::env::temp_dir().join(format!("gbx_deseq2_{}_{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut tsv = String::from("gene");
    for k in 0..counts.len() {
        tsv.push_str(&format!("\ts{}", k + 1));
    }
    tsv.push('\n');
    for i in 0..n {
        tsv.push_str(&format!("g{}", i));
        for c in counts {
            tsv.push_str(&format!("\t{}", c[i]));
        }
        tsv.push('\n');
    }
    let p_counts = dir.join("counts.tsv");
    let p_groups = dir.join("groups.txt");
    let p_out = dir.join("results.tsv");
    let p_info = dir.join("info.txt");
    let p_script = dir.join("deseq2.R");
    std::fs::write(&p_counts, tsv).map_err(|e| e.to_string())?;
let info: String = d.cond.iter().zip(d.batch).map(|(c, b)| format!("{c}\t{b}\n")).collect();
    std::fs::write(&p_groups, format!("condition\tbatch\n{info}")).map_err(|e| e.to_string())?;
    std::fs::write(&p_script, SCRIPT).map_err(|e| e.to_string())?;
    let s = |p: &PathBuf| p.display().to_string();
    let out = run_r(&r, &["--vanilla", &s(&p_script), &s(&p_counts), &s(&p_groups), &s(&p_out), &d.fdr.to_string(), &s(&p_info), &d.lfc_threshold.to_string(), if d.lrt { "lrt" } else { "wald" }])?;
    let result = (|| {
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let last: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
            return Err(format!("DESeq2 failed: {}", last.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" ")));
        }
        let info = std::fs::read_to_string(&p_info).map_err(|e| e.to_string())?;
        let mut il = info.lines();
        let version = il.next().unwrap_or("").to_string();
        let sf: Vec<f64> = il.next().unwrap_or("").split('\t').filter_map(|x| x.parse().ok()).collect();
        let shrink = il.next().unwrap_or("").to_string();
        let cut: f64 = il.next().and_then(|x| x.trim_end_matches('%').parse().ok()).unwrap_or(0.0);
        let df: usize = il.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let text = std::fs::read_to_string(&p_out).map_err(|e| e.to_string())?;
        let num = |x: &str| -> Option<f64> { x.parse::<f64>().ok().filter(|v| v.is_finite()) };
        let mut genes = Vec::with_capacity(n);
        for line in text.lines().skip(1) {
            let c: Vec<&str> = line.split('\t').collect();
            if c.len() < 11 {
                continue;
            }
            let i: usize = c[0].parse().unwrap_or(0);
            // condition means of normalised counts
            let mean = |g: usize| {
                let v: Vec<f64> = (0..counts.len()).filter(|&j| d.cond[j] == g).map(|j| counts[j][i] as f64 / sf.get(j).copied().unwrap_or(1.0)).collect();
                v.iter().sum::<f64>() / v.len().max(1) as f64
            };
            let base = num(c[1]).unwrap_or(0.0);
            genes.push(json!({
                "baseMean": base,
                "meanA": mean(0),
                "meanB": mean(1),
                "log2fc": num(c[2]).unwrap_or(0.0),
                "lfcSe": num(c[3]),
                "stat": num(c[4]),
                "pvalue": num(c[5]),
                "padj": num(c[6]),
                "dispersion": num(c[7]),
                "shrunkLfc": num(c[8]),
                "dispGene": num(c[9]),
                "dispTrend": num(c[10]),
                "outlier": base > 0.0 && num(c[5]).is_none(),
            }));
        }
        let outliers = genes.iter().filter(|g| g["outlier"] == true).count();
        let test = if d.lrt {
            "likelihood-ratio test across all the conditions".to_string()
        } else if d.lfc_threshold > 0.0 {
            format!("Wald test of |log2 fold change| > {}", d.lfc_threshold)
        } else {
            "Wald test".to_string()
        };
        let batch = if d.batch.iter().any(|b| *b != d.batch[0]) { ", adjusted for batch" } else { "" };
        Ok(json!({
            "sizeFactors": sf,
            "genes": genes,
            "tested": true,
            "filterThreshold": cut,
            "residualDf": df,
            "outliers": outliers,
            "method": format!("DESeq2 {version} in R, {test}{batch}"),
            "shrinkage": shrink,
            "note": format!("Shrunken fold changes: {shrink}."),
        }))
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
