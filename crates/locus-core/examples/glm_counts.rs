//! Run the GBX negative-binomial GLM on a count matrix (TSV: gene, samples...)
//!   cargo run --release --example glm_counts -- COUNTS.tsv COND(0,0,1,1) BATCH(0,1,0,1) OUT.tsv [wald|lrt|LFC threshold]
use locus_core::glm::{run, Design};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[0]).unwrap();
    let list = |s: &str| s.split(',').map(|x| x.parse().unwrap()).collect::<Vec<usize>>();
    let (cond, batch) = (list(&a[1]), list(&a[2]));
    let mode = a.get(4).map(|s| s.as_str()).unwrap_or("wald");
    let mut genes = Vec::new();
    let mut cols = vec![Vec::new(); cond.len()];
    for l in text.lines().skip(1) {
        let p: Vec<&str> = l.split('\t').collect();
        genes.push(p[0]);
        for j in 0..cond.len() {
            cols[j].push(p[j + 1].parse::<u32>().unwrap());
        }
    }
    let t = std::time::Instant::now();
    let r = run(&Design { counts: &cols, cond: &cond, batch: &batch, fdr: 0.05, lfc_threshold: mode.parse().unwrap_or(0.0), lrt: mode == "lrt" }).unwrap();
    eprintln!("{} genes in {:?}; trend {:?}; filter {:.3}; outliers {}", genes.len(), t.elapsed(), r.trend, r.filter_threshold, r.outliers);
    let f = |v: Option<f64>| v.map(|x| format!("{x:e}")).unwrap_or_else(|| "NA".into());
    let mut o = String::from("gene\tbaseMean\tlfc\tse\tstat\tp\tq\tdisp\tshr\tgw\n");
    for (g, x) in genes.iter().zip(&r.genes) {
        o.push_str(&format!("{g}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n", x.base_mean, x.log2fc, f(x.lfc_se), f(x.stat), f(x.pvalue), f(x.padj), f(x.dispersion), f(x.shrunk_lfc), f(x.disp_gene)));
    }
    std::fs::write(&a[3], o).unwrap();
}
