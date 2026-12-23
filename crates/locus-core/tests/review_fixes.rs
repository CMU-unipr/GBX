//! Cases found while reviewing the code: each one was wrong or could crash before the fix.
use locus_core::bam::CountModel;
use locus_core::tracks::{self, TrackData};
use locus_core::{codons, edit, io};

/// 60 nt gene `ATG AAA GGC ... TAA` at 11..70 on a 100 bp record, plus a gene whose start is missing.
fn genome(extra: &str) -> locus_core::model::Genome {
    let cds = "ATGAAAGGCGCGCTGGAAACCGATCCGAAACTGGTGCATGAAGCGATTCGCAACCAGTAA";
    let seq = format!("{}{}{}", "CTCTCTCTCT", cds, "AGAGAGAGAGAGAGAGAGAGAGAGAGAGAG");
    let mut body = String::new();
    for (i, c) in seq.as_bytes().chunks(60).enumerate() {
        body.push_str(&format!("{:>9} {}\n", i * 60 + 1, String::from_utf8_lossy(c).to_lowercase()));
    }
    let text = format!(
        "LOCUS       test 100 bp DNA linear BCT 01-JAN-2026\nFEATURES             Location/Qualifiers\n     gene            11..70\n                     /locus_tag=\"G1\"\n     CDS             11..70\n                     /locus_tag=\"G1\"\n                     /note=\"the \"\"best\"\" gene\"\n{extra}ORIGIN\n{body}//\n"
    );
    io::load_bytes("t.gb", "t.gb", text.into_bytes()).unwrap()
}

fn effects(g: &locus_core::model::Genome, vcf: &str) -> Vec<(String, String)> {
    let model = CountModel::build(g);
    let t = tracks::load(1, "v.vcf", format!("##fileformat=VCFv4.2\n{vcf}").into_bytes(), g, &model).unwrap();
    match t.data {
        TrackData::Variants { items } => items.into_iter().map(|v| (v.effect, v.change)).collect(),
        _ => panic!("not variants"),
    }
}

#[test]
fn insertion_after_the_last_base_before_a_gene_is_inside_the_gene() {
    let g = genome("");
    // POS 10 is the unchanged base before the gene: the inserted base lands in codon 1
    let e = effects(&g, "test\t10\t.\tT\tTA\t.\t.\t.\n");
    assert_eq!(e[0].0, "frameshift");
    // and one anchored on the last base of the gene is after it
    let e = effects(&g, "test\t70\t.\tA\tAG\t.\t.\t.\n");
    assert_ne!(e[0].0, "frameshift");
}

#[test]
fn codon_start_shifts_the_reading_frame() {
    // the same gene annotated without its first base: codons are read from the third base of the feature
    let g = genome("     CDS             <12..70\n                     /locus_tag=\"G2\"\n                     /codon_start=3\n");
    // G1: position 14 is codon 2 (AAA>GAA, Lys>Glu). G2 alone would read it in the same frame thanks to codon_start.
    let model = CountModel::build(&g);
    let mut v = vec![];
    let t = tracks::load(1, "v.vcf", b"##fileformat=VCFv4.2\ntest\t14\t.\tA\tG\t.\t.\t.\n".to_vec(), &g, &model).unwrap();
    if let TrackData::Variants { items } = t.data {
        v = items;
    }
    assert_eq!(v[0].codon, "AAA>GAA");
    // only the partial gene: without /codon_start the codon would be read as TGA
    let fa = io::load_bytes("c.fa", "c.fa", format!(">test\n{}\n", String::from_utf8_lossy(&g.records[0].sequence)).into_bytes()).unwrap();
    let part = edit::add_feature(&fa, 0, "CDS", 11, 70, 1, vec![("locus_tag".into(), "G2".into()), ("codon_start".into(), "3".into())]).unwrap().0;
    let e = effects(&part, "test\t14\t.\tA\tG\t.\t.\t.\n");
    assert_eq!(e[0], ("missense".to_string(), "p.Lys1Glu".to_string()));
    // empty or non-ASCII alleles are skipped, never a crash
    assert!(tracks::load(2, "v.vcf", "##fileformat=VCFv4.2\ntest\t14\t.\t\tG\t.\t.\t.\ntest\t14\t.\tA\tG,\t.\t.\t.\n".as_bytes().to_vec(), &g, &model).is_ok());
}

#[test]
fn genbank_output_keeps_quotes_and_puts_the_gene_before_its_cds() {
    let g = genome("");
    let (g2, _) = edit::add_feature(&g, 0, "misc_feature", 80, 90, 1, vec![]).unwrap();
    let text = edit::genbank(&g2, (2026, 12, 23));
    assert!(text.contains("/note=\"the \"\"best\"\" gene\""), "{text}");
    assert!(text.find("     gene ").unwrap() < text.find("     CDS ").unwrap());
    // what was written can be read again, with the same note
    let back = io::load_bytes("t.gb", "t.gb", text.into_bytes()).unwrap();
    assert_eq!(back.features.iter().find(|f| f.kind == "CDS").unwrap().qualifier("note"), Some("the \"best\" gene"));
}

#[test]
fn a_gene_cut_in_the_middle_of_a_codon_does_not_break_codon_counts() {
    // 91 bases: not a multiple of three, and the last three (TAA) are not a codon in frame
    let cds = format!("ATG{}CTAA", "GCT".repeat(28));
    let text = format!(">c\nCCCC{cds}CCCC\n");
    let mut g = io::load_bytes("c.fa", "c.fa", text.into_bytes()).unwrap();
    g = edit::add_feature(&g, 0, "CDS", 4, 4 + cds.len() as u64, 1, vec![("locus_tag".into(), "P1".into())]).unwrap().0;
    let u = codons::codon_usage(&g, &CountModel::build(&g), 11);
    assert!(u.codons.iter().all(|c| c.count < 1000), "a count wrapped around");
}

#[test]
fn two_products_of_one_gene_are_counted_as_one_gene() {
    // as infB or dnaX in E. coli K-12: a long and a short protein, same locus_tag
    let g = genome("     CDS             29..70\n                     /locus_tag=\"G1\"\n                     /product=\"short form\"\n     CDS             80..95\n                     /locus_tag=\"G9\"\n");
    let m = CountModel::build(&g);
    let tags: Vec<&str> = m.features.iter().map(|&f| g.features[f as usize].qualifier("locus_tag").unwrap()).collect();
    assert_eq!(tags, ["G1", "G9"]);
    assert_eq!(m.also[0].len(), 1);
    assert_eq!(g.features[m.features[0] as usize].location.min_start(), 10, "the longer feature represents the gene");
    assert_eq!(m.length, [60, 16]);
    assert_eq!(locus_core::bam::saf(&g, &m).matches("G1\t").count(), 2);
}
