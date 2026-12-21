//! The example bundled with the app: differential expression and unannotated
//! transcripts must find what the simulation put in.

use std::time::Duration;

use locus_core::State;
use serde_json::{json, Value};

fn path(rel: &str) -> String {
    format!("{}/../../testdata/example/{}", env!("CARGO_MANIFEST_DIR"), rel)
}

fn setup() -> (State, u32, Vec<u32>) {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("example_genome.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap() as u32;
    let mut ids = Vec::new();
    for b in ["control_1", "control_2", "control_3", "heat_1", "heat_2", "heat_3"] {
        let s = st.dispatch("add_bam", json!({ "genomeId": gid, "path": path(&format!("{b}.bam")) })).unwrap();
        ids.push(s["id"].as_u64().unwrap() as u32);
    }
    for _ in 0..1500 {
        let list = st.dispatch("list_samples", json!({ "genomeId": gid })).unwrap();
        if list.as_array().unwrap().iter().all(|s| s["status"] == "done") {
            return (st, gid, ids);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("scan did not finish");
}

fn truth(file: &str) -> Vec<Vec<String>> {
    std::fs::read_to_string(path(file))
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split('\t').map(|s| s.to_string()).collect())
        .collect()
}

#[test]
fn example_finds_the_simulated_signals() {
    let (st, gid, ids) = setup();
    // differential expression: most simulated changes, no false positives
    let de = st
        .dispatch("differential_expression", json!({ "genomeId": gid, "sampleIds": ids, "groups": [0, 0, 0, 1, 1, 1] }))
        .unwrap();
    let feats = st.dispatch("list_features", json!({ "genomeId": gid })).unwrap();
    let tag = |id: u64| -> String {
        feats.as_array().unwrap().iter().find(|f| f["id"].as_u64() == Some(id)).unwrap()["locusTag"].as_str().unwrap().to_string()
    };
    let changed: Vec<String> = truth("simulated_true_fold_changes.tsv").into_iter().filter(|r| r[3] != "0.0").map(|r| r[0].clone()).collect();
    let mut tp = 0;
    let mut fp = 0;
    for (fid, g) in de["featureIds"].as_array().unwrap().iter().zip(de["result"]["genes"].as_array().unwrap()) {
        if g["padj"].as_f64().is_some_and(|p| p < 0.05) {
            if changed.contains(&tag(fid.as_u64().unwrap())) { tp += 1 } else { fp += 1 }
        }
    }
    assert!(tp >= 8, "found {tp} of {} changed genes", changed.len());
    assert!(fp <= 1, "{fp} false positives");

    // unannotated transcripts: at least 4 of the 6 hidden ones
    let r: Value = st
        .dispatch("find_transcripts", json!({ "genomeId": gid, "sampleIds": ids, "groups": [0, 0, 0, 1, 1, 1], "conditions": 2 }))
        .unwrap();
    let names: Vec<String> = st.dispatch("genome_info", json!({ "genomeId": gid })).unwrap()["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["name"].as_str().unwrap().to_string())
        .collect();
    let regions = r["regions"].as_array().unwrap();
    let mut found = 0;
    for t in truth("simulated_unannotated_transcripts.tsv") {
        let (rec, s, e): (String, u64, u64) = (t[1].clone(), t[2].parse().unwrap(), t[3].parse().unwrap());
        let strand = if t[4] == "+" { 1 } else { -1 };
        if regions.iter().any(|x| {
            names[x["record"].as_u64().unwrap() as usize] == rec
                && x["strand"].as_i64() == Some(strand)
                && x["start"].as_u64().unwrap() < e
                && x["end"].as_u64().unwrap() >= s
        }) {
            found += 1;
        }
    }
    assert!(found >= 4, "found {found} of 6 unannotated transcripts");

    // predictions: operons supported by RNA-seq, and a motif search that finds an exact site
    let p = st.dispatch("predict_elements", json!({ "genomeId": gid, "sampleIds": ids })).unwrap();
    assert!(p["usedRnaSeq"].as_bool().unwrap());
    assert!(!p["operons"].as_array().unwrap().is_empty());
    assert_eq!(p["rbs"].as_array().unwrap().len(), p["genes"].as_array().unwrap().iter().filter(|g| g["kind"] == "CDS").count());
    let m = st.dispatch("motif_search", json!({ "genomeId": gid, "pattern": "TTGACA", "mismatches": 0 })).unwrap();
    let hit = &m["hits"][0];
    let seq = st
        .dispatch("get_sequence", json!({ "genomeId": gid, "record": hit["record"], "start": hit["start"], "end": hit["end"] }))
        .unwrap();
    let s = seq["seq"].as_str().unwrap().to_string();
    let rc: String = s.chars().rev().map(|c| match c { 'A' => 'T', 'T' => 'A', 'C' => 'G', 'G' => 'C', x => x }).collect();
    assert!(s == "TTGACA" || rc == "TTGACA", "{s}");
    assert!(regions.len() <= 10, "too many regions: {}", regions.len());
}

#[test]
fn example_tracks_load_and_variants_are_annotated() {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("example_genome.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap();
    // VCF names the contig with its version (.1), the BED file without: both must match
    let vcf = st.dispatch("add_track", json!({ "genomeId": gid, "path": path("example_variants.vcf") })).unwrap();
    assert_eq!(vcf["count"], 9);
    assert!(vcf["unmatched"].as_array().unwrap().is_empty());
    let bed = st.dispatch("add_track", json!({ "genomeId": gid, "path": path("example_regions.bed") })).unwrap();
    assert_eq!(bed["count"], 6);
    assert!(bed["unmatched"].as_array().unwrap().is_empty());
    let sig = st.dispatch("add_track", json!({ "genomeId": gid, "path": path("example_signal.bedgraph") })).unwrap();
    assert_eq!(sig["kind"], "signal");
    assert!(sig["max"].as_f64().unwrap() > 20.0);
    let v: Value = st.dispatch("list_variants", json!({ "trackId": vcf["id"] })).unwrap();
    let effects: Vec<&str> = v["items"].as_array().unwrap().iter().map(|x| x["effect"].as_str().unwrap()).collect();
    for e in ["missense", "frameshift", "in-frame deletion", "upstream", "synonymous", "start changed"] {
        assert!(effects.contains(&e), "missing {e}: {effects:?}");
    }
    // the signal has a peak somewhere: max per bin over the first contig
    let r: Value = st.dispatch("track_region", json!({ "trackId": sig["id"], "record": 0, "start": 0, "end": 60709, "bins": 100 })).unwrap();
    let mx = r["bins"].as_array().unwrap().iter().filter_map(|b| b.as_f64()).fold(0.0, f64::max);
    assert!(mx > 10.0);
}

#[test]
fn vcf_alleles_frequencies_and_ref_check() {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("example_genome.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap();
    let s: Value = st.dispatch("get_sequence", json!({ "genomeId": gid, "record": 0, "start": 30000, "end": 30010 })).unwrap();
    let seq = s["seq"].as_str().unwrap().to_string();
    let r0 = &seq[0..1];
    let other = |b: &str, k: usize| ["A", "C", "G", "T"].iter().filter(|x| **x != b).nth(k).unwrap().to_string();
    let (a1, a2) = (other(r0, 0), other(r0, 1));
    let wrong = other(&seq[5..6], 0);
    let vcf = format!(
        "##fileformat=VCFv4.2\n#CHROM\tPOS\tID\tREF\tALT\tQUAL\tFILTER\tINFO\tFORMAT\tS1\n\
         NZ_TSY010000001\t30001\t.\t{r0}\t{a1},{a2}\t50\tPASS\tDP=40;AF=0.25,0.70\tGT\t1/2\n\
         NZ_TSY010000001\t30001\t.\t{r0}\t{a1},{a2}\t50\tPASS\t.\tGT:AD:DP\t1/2:10,20,10:40\n\
         NZ_TSY010000001\t30006\t.\t{wrong}\t{r0}\t50\tPASS\t.\n"
    );
    let t = st.dispatch("add_track_text", json!({ "genomeId": gid, "name": "multi.vcf", "text": vcf })).unwrap();
    let v: Value = st.dispatch("list_variants", json!({ "trackId": t["id"] })).unwrap();
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.len(), 5);
    // INFO AF is per allele
    assert_eq!(items[0]["alt"], a1.as_str());
    assert!((items[0]["freq"].as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert!((items[1]["freq"].as_f64().unwrap() - 0.70).abs() < 1e-9);
    assert_eq!(items[0]["depth"].as_f64().unwrap(), 40.0);
    // AD: allele 1 = 20/40, allele 2 = 10/40; DP from FORMAT
    assert!((items[2]["freq"].as_f64().unwrap() - 0.5).abs() < 1e-9);
    assert!((items[3]["freq"].as_f64().unwrap() - 0.25).abs() < 1e-9);
    assert_eq!(items[3]["depth"].as_f64().unwrap(), 40.0);
    // a REF that does not match the genome is flagged, not annotated
    assert_eq!(items[4]["effect"], "REF mismatch");
}

#[test]
fn features_fasta_nucleotide_and_protein() {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("example_genome.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap();
    let feats = st.dispatch("list_features", json!({ "genomeId": gid })).unwrap();
    let rows = feats.as_array().unwrap();
    let pick = |kind: &str| rows.iter().find(|r| r["kind"] == kind).unwrap()["id"].as_u64().unwrap();
    let (cds, rrna) = (pick("CDS"), pick("rRNA"));
    let dna = st.dispatch("features_fasta", json!({ "genomeId": gid, "ids": [cds, rrna], "molecule": "dna" })).unwrap();
    assert_eq!(dna["count"], 2);
    let text = dna["fasta"].as_str().unwrap();
    assert_eq!(text.matches('>').count(), 2);
    for line in text.lines().filter(|l| !l.starts_with('>')) {
        assert!(line.len() <= 60 && line.bytes().all(|b| b"ACGTN".contains(&b)), "{line}");
    }
    let aa = st.dispatch("features_fasta", json!({ "genomeId": gid, "ids": [cds, rrna], "molecule": "protein" })).unwrap();
    assert_eq!(aa["count"], 1, "only the CDS has a protein");
    assert_eq!(aa["skipped"].as_array().unwrap().len(), 1);
    let prot: String = aa["fasta"].as_str().unwrap().lines().skip(1).collect();
    assert!(prot.starts_with('M') && !prot.trim_end_matches('*').contains('*'), "{prot}");
}

#[test]
fn gene_table_primers_and_similarity_search() {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("example_genome.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap();
    let rows = st.dispatch("list_features", json!({ "genomeId": gid })).unwrap();
    let cds: Vec<u64> = rows.as_array().unwrap().iter().filter(|r| r["kind"] == "CDS").map(|r| r["id"].as_u64().unwrap()).take(4).collect();

    // Excel table of the genes: a valid zip (xlsx) with one row per gene
    let t = st.dispatch("features_table", json!({ "genomeId": gid, "ids": cds, "format": "xlsx" })).unwrap();
    assert_eq!(t["count"], 4);
    assert!(t["base64"].as_str().unwrap().starts_with("UEsDB"), "xlsx files are zip archives");
    let csv = st.dispatch("features_table", json!({ "genomeId": gid, "ids": cds, "format": "tsv" })).unwrap();
    assert_eq!(csv["count"], 4);

    // the best qPCR pair of each gene
    let p = st.dispatch("design_primers_batch", json!({ "genomeId": gid, "ids": cds })).unwrap();
    let p = p.as_array().unwrap();
    assert_eq!(p.len(), 4);
    assert!(p.iter().filter(|r| !r["pair"].is_null()).count() >= 3);

    // every protein finds itself first, 100 % identical, in the same genome
    let r = st.dispatch("homology_search", json!({ "genomeId": gid, "ids": cds, "molecule": "protein", "targets": [gid] })).unwrap();
    for q in r["queries"].as_array().unwrap() {
        let top = &q["hits"][0];
        assert_eq!(top["self"], true, "{}", q["label"]);
        assert!((top["identity"].as_f64().unwrap() - 100.0).abs() < 1e-9);
        assert!((top["qCov"].as_f64().unwrap() - 100.0).abs() < 1e-9);
    }
    // the same with DNA: the gene region itself (cds[0], prfB, has a programmed
    // frameshift: its spliced DNA aligns to the genome with one gap, as it should)
    let r = st.dispatch("homology_search", json!({ "genomeId": gid, "ids": [cds[1]], "molecule": "dna", "targets": [gid] })).unwrap();
    let top = &r["queries"][0]["hits"][0];
    assert_eq!(top["featureId"].as_u64(), Some(cds[1]));
    assert!((top["identity"].as_f64().unwrap() - 100.0).abs() < 1e-9);
    // a pasted protein is recognised as protein
    let r = st.dispatch("homology_search", json!({ "fasta": ">x\nMKTAYIAKQRQISFVKSHFSRQLEERLGLIEVQ", "molecule": "auto", "targets": [gid] })).unwrap();
    assert_eq!(r["queries"][0]["molecule"], "protein");
}
