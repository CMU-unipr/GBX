//! BAM support: counts must equal featureCounts (expected values stored in
//! testdata/rnaseq/featurecounts_expected.tsv), coverage and reads must be
//! consistent.

use std::collections::HashMap;
use std::time::Duration;

use locus_core::State;
use serde_json::{json, Value};

fn path(rel: &str) -> String {
    format!("{}/../../testdata/{}", env!("CARGO_MANIFEST_DIR"), rel)
}

fn setup() -> (State, u32, Vec<u32>) {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("small_multi.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap() as u32;
    let mut ids = Vec::new();
    for b in ["rnaseq/ctrl_1.bam", "rnaseq/stress_1.bam", "rnaseq/pe_1.bam"] {
        let s = st.dispatch("add_bam", json!({ "genomeId": gid, "path": path(b) })).unwrap();
        ids.push(s["id"].as_u64().unwrap() as u32);
    }
    for _ in 0..600 {
        let list = st.dispatch("list_samples", json!({ "genomeId": gid })).unwrap();
        let list = list.as_array().unwrap();
        assert!(list.iter().all(|s| s["status"] != "failed"), "{:?}", list);
        if list.iter().all(|s| s["status"] == "done") {
            return (st, gid, ids);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("scan did not finish");
}

fn expected() -> HashMap<String, Vec<u32>> {
    let text = std::fs::read_to_string(path("rnaseq/featurecounts_expected.tsv")).unwrap();
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("label"))
        .map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            (p[0].to_string(), p[1..].iter().map(|x| x.parse().unwrap()).collect())
        })
        .collect()
}

#[test]
fn counts_equal_featurecounts() {
    let (st, gid, ids) = setup();
    let exp = expected();
    for (mode, lib) in ["unstranded", "forward", "reverse"].iter().enumerate() {
        let c: Value = st
            .dispatch("get_counts", json!({ "genomeId": gid, "sampleIds": ids, "library": lib }))
            .unwrap();
        let feats = c["features"].as_array().unwrap();
        let cols = c["counts"].as_array().unwrap();
        assert_eq!(cols.len(), 3);
        for (i, f) in feats.iter().enumerate() {
            let label = f["label"].as_str().unwrap();
            let e = &exp[label];
            let se_ctrl = e[mode * 2];
            let se_stress = e[mode * 2 + 1];
            let pe = e[6 + mode];
            assert_eq!(cols[0][i].as_u64().unwrap() as u32, se_ctrl, "{} ctrl {}", label, lib);
            assert_eq!(cols[1][i].as_u64().unwrap() as u32, se_stress, "{} stress {}", label, lib);
            assert_eq!(cols[2][i].as_u64().unwrap() as u32, pe, "{} paired {}", label, lib);
        }
    }
}

#[test]
fn library_type_is_inferred() {
    let (st, gid, _) = setup();
    let list = st.dispatch("list_samples", json!({ "genomeId": gid })).unwrap();
    for s in list.as_array().unwrap() {
        assert_eq!(s["result"]["inferredLibrary"], "reverse", "{}", s["name"]);
    }
    assert_eq!(list[2]["result"]["paired"], true);
    assert_eq!(list[0]["result"]["paired"], false);
}

#[test]
fn coverage_summary_matches_fine_coverage() {
    let (st, _, ids) = setup();
    // 32 bins over 3200 bp -> summary bins (100 bp each); 3200 bins -> per base
    let coarse = st
        .dispatch("get_coverage", json!({ "sampleId": ids[0], "record": 0, "start": 0, "end": 6400, "bins": 32 }))
        .unwrap();
    let fine = st
        .dispatch("get_coverage", json!({ "sampleId": ids[0], "record": 0, "start": 0, "end": 6400, "bins": 3200 }))
        .unwrap();
    let total = |v: &Value, k: &str, w: f64| v[k].as_array().unwrap().iter().map(|x| x.as_f64().unwrap() * w).sum::<f64>();
    for k in ["forward", "reverse"] {
        let a = total(&coarse, k, 200.0);
        let b = total(&fine, k, 2.0);
        assert!(a > 1000.0, "no coverage on {}", k);
        assert!((a - b).abs() / b < 0.02, "{}: {} vs {}", k, a, b);
    }
}

#[test]
fn reads_with_mismatches() {
    let (st, _, ids) = setup();
    let r = st
        .dispatch("get_reads", json!({ "sampleId": ids[0], "record": 0, "start": 300, "end": 1800 }))
        .unwrap();
    let reads = r["reads"].as_array().unwrap();
    assert!(reads.len() > 100);
    assert!(reads.iter().any(|x| x.get("mm").is_some()), "simulated substitutions must show as mismatches");
    let limited = st
        .dispatch("get_reads", json!({ "sampleId": ids[0], "record": 0, "start": 300, "end": 1800, "limit": 50 }))
        .unwrap();
    assert_eq!(limited["reads"].as_array().unwrap().len(), 50);
    assert_eq!(limited["total"], r["total"]);
}

#[test]
fn errors_are_clear() {
    let st = State::new();
    let info = st.dispatch("open_path", json!({ "path": path("small_multi.gbk") })).unwrap();
    let gid = info["id"].as_u64().unwrap();
    let e = st
        .dispatch("add_bam", json!({ "genomeId": gid, "path": path("small_multi.gbk") }))
        .unwrap_err();
    assert!(e.contains("BAM"), "{}", e);
    // a BAM without index
    let tmp = std::env::temp_dir().join("locus_noindex.bam");
    std::fs::copy(path("rnaseq/ctrl_1.bam"), &tmp).unwrap();
    let _ = std::fs::remove_file(tmp.with_extension("bam.bai"));
    let e = st
        .dispatch("add_bam", json!({ "genomeId": gid, "path": tmp.to_string_lossy() }))
        .unwrap_err();
    assert!(e.contains("samtools index"), "{}", e);
}
