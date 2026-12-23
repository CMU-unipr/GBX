//! Whole-genome exports, search in a database of the user, undo and redo.
use locus_core::api::State;
use serde_json::json;

fn open() -> (State, u64) {
    let st = State::new();
    let path = format!("{}/../../testdata/example/example_genome.gbk", env!("CARGO_MANIFEST_DIR"));
    let id = st.dispatch("open_path", json!({ "path": path })).unwrap()["id"].as_u64().unwrap();
    (st, id)
}

#[test]
fn exports_of_whole_sets() {
    let (st, id) = open();
    let get = |what: &str| st.dispatch("export_set", json!({ "genomeId": id, "what": what, "length": 200 })).unwrap();
    let prot = get("proteins");
    assert_eq!(prot["count"], 43);
    let text = prot["text"].as_str().unwrap();
    assert_eq!(text.matches('>').count(), 43);
    assert!(!text.contains('*'), "no stop in the proteins");
    assert_eq!(get("cds")["count"], 43);
    assert_eq!(get("genes")["count"], 49);
    let up = get("upstream");
    for entry in up["text"].as_str().unwrap().split('>').skip(1) {
        let seq: String = entry.lines().skip(1).collect();
        assert!(seq.len() <= 200, "upstream regions never exceed the asked length");
    }
    assert!(get("intergenic")["count"].as_u64().unwrap() > 10);
    let gff = get("gff3");
    let g = gff["text"].as_str().unwrap();
    assert!(g.starts_with("##gff-version 3") && g.contains("##FASTA"));
    for l in g.lines().take_while(|l| !l.starts_with("##FASTA")).filter(|l| !l.starts_with('#')) {
        let c: Vec<&str> = l.split('\t').collect();
        assert_eq!(c.len(), 9, "{l}");
        assert!(c[3].parse::<u64>().unwrap() <= c[4].parse::<u64>().unwrap());
        if c[2] == "CDS" {
            assert!(matches!(c[7], "0" | "1" | "2"));
        }
    }
    let s = st.dispatch("genome_summary", json!({ "genomeId": id })).unwrap();
    assert_eq!(s["cds"], 43);
    assert_eq!(s["genes"], 49);
    assert_eq!(s["totalLength"], 78429);
    assert!(s["coding"].as_f64().unwrap() > 80.0 && s["coding"].as_f64().unwrap() <= 100.0);
}

#[test]
fn search_in_own_database_and_between_genomes() {
    let (st, id) = open();
    let prot = st.dispatch("export_set", json!({ "genomeId": id, "what": "proteins" })).unwrap();
    let fasta: String = prot["text"].as_str().unwrap().split('>').skip(1).take(8).map(|e| format!(">{e}")).collect();
    let r = st.dispatch("db_search", json!({ "genomeId": id, "dbFasta": fasta, "minCoverage": 90 })).unwrap();
    assert_eq!(r["molecule"], "protein");
    assert_eq!(r["database"]["sequences"], 8);
    assert_eq!(r["queried"], 43);
    assert!(r["withHit"].as_u64().unwrap() >= 8);
    let first = r["rows"].as_array().unwrap().iter().find(|x| !x["hits"].as_array().unwrap().is_empty()).unwrap();
    assert_eq!(first["hits"][0]["hit"], first["label"], "each protein finds itself first");
    assert_eq!(first["hits"][0]["identity"], 100.0);
    // a strict identity threshold cannot give more hits
    let strict = st.dispatch("db_search", json!({ "genomeId": id, "dbFasta": fasta, "minIdentity": 99.9, "minCoverage": 99.9 })).unwrap();
    assert!(strict["withHit"].as_u64().unwrap() <= r["withHit"].as_u64().unwrap());
    // DNA database, recognised automatically
    let nt = st.dispatch("export_set", json!({ "genomeId": id, "what": "cds" })).unwrap();
    let nfa: String = nt["text"].as_str().unwrap().split('>').skip(1).take(5).map(|e| format!(">{e}")).collect();
    let d = st.dispatch("db_search", json!({ "genomeId": id, "dbFasta": nfa })).unwrap();
    assert_eq!(d["molecule"], "dna");
    assert!(d["withHit"].as_u64().unwrap() >= 5);
    // the genome against itself: every protein is its own reciprocal best hit
    let me = st.dispatch("db_search", json!({ "genomeId": id, "targetGenome": id, "reciprocal": true })).unwrap();
    assert_eq!(me["withHit"], 43);
    assert!(me["rows"].as_array().unwrap().iter().all(|x| x["hits"][0]["reciprocal"] == true || x["hits"][0]["identity"] == 100.0));
}

#[test]
fn undo_and_redo_of_edits() {
    let (st, id) = open();
    let before = st.dispatch("list_features", json!({ "genomeId": id })).unwrap().as_array().unwrap().len();
    assert!(st.dispatch("undo_edit", json!({ "genomeId": id })).is_err(), "nothing to undo yet");
    let a = st.dispatch("add_feature", json!({ "genomeId": id, "record": 0, "kind": "misc_feature", "start": 100, "end": 200, "strand": 1 })).unwrap();
    assert_eq!(a["canUndo"], true);
    let n = |st: &State| st.dispatch("list_features", json!({ "genomeId": id })).unwrap().as_array().unwrap().len();
    assert_eq!(n(&st), before + 1);
    let u = st.dispatch("undo_edit", json!({ "genomeId": id })).unwrap();
    assert_eq!((u["canUndo"].as_bool(), u["canRedo"].as_bool()), (Some(false), Some(true)));
    assert_eq!(n(&st), before);
    let r = st.dispatch("redo_edit", json!({ "genomeId": id })).unwrap();
    assert_eq!((r["canUndo"].as_bool(), r["canRedo"].as_bool()), (Some(true), Some(false)));
    assert_eq!(n(&st), before + 1);
    // a new change after an undo forgets what could be done again
    st.dispatch("undo_edit", json!({ "genomeId": id })).unwrap();
    let b = st.dispatch("add_feature", json!({ "genomeId": id, "record": 0, "kind": "misc_feature", "start": 300, "end": 400, "strand": -1 })).unwrap();
    assert_eq!(b["canRedo"], false);
}

#[test]
fn motif_from_known_sites() {
    let (st, id) = open();
    // sites taken from the genome itself must be found again, best first
    let seq = st.dispatch("get_sequence", json!({ "genomeId": id, "record": 0, "start": 0, "end": 4000 })).unwrap();
    let s = seq["seq"].as_str().unwrap().to_string();
    let sites: Vec<String> = [500usize, 1500, 2500].iter().map(|&i| s[i..i + 16].to_string()).collect();
    let r = st.dispatch("motif_search", json!({ "genomeId": id, "sites": sites, "minScore": 60 })).unwrap();
    let hits = r["hits"].as_array().unwrap();
    assert!(hits.len() >= 3);
    let starts: Vec<u64> = hits.iter().filter(|h| h["record"] == 0).map(|h| h["start"].as_u64().unwrap()).collect();
    for i in [500u64, 1500, 2500] {
        assert!(starts.contains(&i), "the site at {i} is found");
    }
    assert!(hits.windows(2).all(|w| w[0]["score"].as_f64() >= w[1]["score"].as_f64()), "best first");
    assert_eq!(r["consensus"].as_str().unwrap().len(), 16);
    // unequal lengths are refused with a clear message
    assert!(st.dispatch("motif_search", json!({ "genomeId": id, "sites": ["ACGTAC", "ACGT"] })).is_err());
}
