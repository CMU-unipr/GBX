//! Time loading and querying a genome file: `cargo run --release --example bench -- FILE`
use std::time::Instant;

fn main() {
    let path = std::env::args().nth(1).expect("usage: bench FILE");
    let st = locus_core::State::new();
    let t = Instant::now();
    let info = st.open_path(&path).expect("open");
    println!(
        "loaded {} records, {} features, {} bp in {:.2?}",
        info.records.len(),
        info.feature_count,
        info.total_length,
        t.elapsed()
    );
    for w in info.warnings.iter().take(5) {
        println!("warning: {}", w);
    }
    let id = info.id;
    let t = Instant::now();
    let r = st
        .dispatch(
            "get_features",
            serde_json::json!({"genomeId": id, "record": 0, "start": 0, "end": info.records[0].length}),
        )
        .unwrap();
    println!(
        "whole record 0: {} features in {:.2?}",
        r["features"].as_array().unwrap().len(),
        t.elapsed()
    );
    let t = Instant::now();
    for i in 0..1000u64 {
        let s = (i * 3001) % info.records[0].length;
        st.dispatch(
            "get_features",
            serde_json::json!({"genomeId": id, "record": 0, "start": s, "end": s + 20000}),
        )
        .unwrap();
    }
    println!("1000 window queries (20 kb): {:.2?}", t.elapsed());
    let t = Instant::now();
    let h = st
        .dispatch("search", serde_json::json!({"genomeId": id, "query": "ribosomal"}))
        .unwrap();
    println!("search 'ribosomal': {} hits in {:.2?}", h.as_array().unwrap().len(), t.elapsed());
}
