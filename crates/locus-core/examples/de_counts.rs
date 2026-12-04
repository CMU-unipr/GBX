//! Run GBX's differential expression on a count matrix (TSV: gene, samples...)
//!   cargo run --release --example de_counts -- COUNTS.tsv GROUPS(e.g. 0,0,0,1,1,1) OUT.tsv
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let text = std::fs::read_to_string(&a[0]).unwrap();
    let groups: Vec<u8> = a[1].split(',').map(|x| x.parse().unwrap()).collect();
    let mut lines = text.lines();
    let header: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let ns = header.len() - 1;
    let mut genes = Vec::new();
    let mut cols = vec![Vec::new(); ns];
    for l in lines {
        let p: Vec<&str> = l.split('\t').collect();
        genes.push(p[0].to_string());
        for j in 0..ns {
            cols[j].push(p[j + 1].parse::<u32>().unwrap());
        }
    }
    let r = locus_core::de::run(&cols, &groups, 0.1).unwrap();
    eprintln!("size factors {:?} trend {:?} filter {}", r.size_factors, r.trend, r.filter_threshold);
    let mut out = String::from("gene\tbaseMean\tlog2FC\tlfcSE\tpvalue\tpadj\n");
    let f = |v: Option<f64>| v.map(|x| format!("{x}")).unwrap_or_else(|| "NA".into());
    for (g, x) in genes.iter().zip(&r.genes) {
        out.push_str(&format!("{}\t{}\t{}\t{}\t{}\t{}\n", g, x.base_mean, x.log2fc, f(x.lfc_se), f(x.pvalue), f(x.padj)));
    }
    std::fs::write(&a[2], out).unwrap();
}
