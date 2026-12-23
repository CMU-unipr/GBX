//! Command API shared by the desktop app (Tauri) and the development server.
//! Every command takes JSON arguments and returns JSON. Coordinates are
//! 0-based half-open everywhere; the interface shows them 1-based.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::bam::{self, CountModel, Library, Sample, ScanSettings};
use crate::index::IntervalIndex;
use crate::io;
use crate::model::{Feature, Genome, Strand};
use crate::search::SearchIndex;
use crate::seq;

pub struct LoadedGenome {
    pub id: u32,
    pub genome: Genome,
    pub indexes: Vec<IntervalIndex>,
    pub search: SearchIndex,
    /// Feature ids of each record sorted by start, for next/previous.
    pub by_start: Vec<Vec<u32>>,
    /// Features that receive RNA-seq counts.
    pub count_model: CountModel,
    /// proteins of the CDS with a word index, for similarity searches (built on first use)
    pub proteins: std::sync::OnceLock<crate::homology::ProteinDb>,
    /// encoded DNA of each record, for nucleotide similarity searches
    pub dna_codes: std::sync::OnceLock<Vec<Vec<u8>>>,
}

impl LoadedGenome {
    pub fn new(id: u32, genome: Genome) -> Self {
        let indexes = genome
            .records
            .iter()
            .map(|r| {
                let mut items = Vec::with_capacity(r.features.len());
                for &fid in &r.features {
                    let f = &genome.features[fid as usize];
                    if f.location.wraps_origin() {
                        for s in &f.location.spans {
                            items.push((s.start, s.end, fid));
                        }
                    } else {
                        items.push((f.location.min_start(), f.location.max_end(), fid));
                    }
                }
                IntervalIndex::build(items)
            })
            .collect();
        let search = SearchIndex::build(&genome);
        let by_start = genome
            .records
            .iter()
            .map(|r| {
                let mut ids = r.features.clone();
                ids.sort_by_key(|&i| {
                    let l = &genome.features[i as usize].location;
                    (l.min_start(), l.max_end())
                });
                ids
            })
            .collect();
        let count_model = CountModel::build(&genome);
        LoadedGenome {
            id,
            genome,
            indexes,
            search,
            by_start,
            count_model,
            proteins: std::sync::OnceLock::new(),
            dna_codes: std::sync::OnceLock::new(),
        }
    }
}

#[derive(Default)]
pub struct State {
    genomes: Mutex<HashMap<u32, Arc<LoadedGenome>>>,
    samples: Mutex<HashMap<u32, Arc<Sample>>>,
    /// user tracks (BED, bedGraph, WIG, VCF): id -> (genome id, track)
    tracks: Mutex<HashMap<u32, (u32, Arc<crate::tracks::UserTrack>)>>,
    next_id: AtomicU32,
    /// annotation changes that can be undone and redone: genome id -> (earlier states, undone states)
    history: Mutex<HashMap<u32, (Vec<Arc<LoadedGenome>>, Vec<Arc<LoadedGenome>>)>>,
    /// the running search in a database: genes done, genes in all, stop asked
    search: Arc<SearchProgress>,
    /// downloads of public databases
    downloads: Arc<crate::dbfiles::Downloads>,
}

#[derive(Default)]
pub struct SearchProgress {
    pub done: std::sync::atomic::AtomicUsize,
    pub total: std::sync::atomic::AtomicUsize,
    pub stop: std::sync::atomic::AtomicBool,
    pub running: std::sync::atomic::AtomicBool,
}

// ---------- JSON shapes ----------

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RecordInfo {
    pub index: u32,
    pub name: String,
    pub accession: String,
    pub definition: String,
    pub organism: String,
    pub length: u64,
    pub circular: bool,
    pub has_sequence: bool,
    pub feature_count: usize,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GenomeInfo {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub format: crate::model::Format,
    pub records: Vec<RecordInfo>,
    pub feature_count: usize,
    pub total_length: u64,
    pub kinds: Vec<(String, usize)>,
    pub warnings: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeatureLite {
    pub id: u32,
    pub record: u32,
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub locus_tag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gene: Option<String>,
    pub start: u64,
    pub end: u64,
    pub strand: i8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spans: Option<Vec<[i64; 3]>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pseudo: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_child: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partial5: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partial3: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub wraps: bool,
    /// 1-based codon start of a CDS, only when it is not 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub codon_start: Option<u8>,
}

impl FeatureLite {
    pub fn from(f: &Feature) -> Self {
        let l = &f.location;
        FeatureLite {
            id: f.id,
            record: f.record,
            kind: f.kind.clone(),
            name: f.name.clone(),
            locus_tag: f.qualifier("locus_tag").map(|s| s.to_string()),
            product: f.qualifier("product").map(|s| s.to_string()),
            gene: f.qualifier("gene").map(|s| s.to_string()),
            start: l.min_start(),
            end: l.max_end(),
            strand: l.strand().as_i8(),
            spans: if l.spans.len() > 1 {
                Some(
                    l.spans
                        .iter()
                        .map(|s| [s.start as i64, s.end as i64, s.strand.as_i8() as i64])
                        .collect(),
                )
            } else {
                None
            },
            pseudo: f.is_pseudo(),
            has_child: f.has_child,
            partial5: l.partial5,
            partial3: l.partial3,
            wraps: l.wraps_origin(),
            codon_start: f
                .qualifier("codon_start")
                .and_then(|v| v.trim().parse::<u8>().ok())
                .filter(|&c| c == 2 || c == 3),
        }
    }
}

// ---------- argument shapes ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GenomeArg {
    genome_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RangeArg {
    genome_id: u32,
    record: u32,
    start: u64,
    end: u64,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BinsArg {
    genome_id: u32,
    record: u32,
    #[serde(default)]
    start: Option<u64>,
    #[serde(default)]
    end: Option<u64>,
    bins: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TableArg {
    genome_id: u32,
    ids: Vec<u32>,
    /// "xlsx", "csv" or "tsv"
    format: String,
    /// write here; empty = return the bytes (base64) for a browser download
    #[serde(default)]
    path: String,
    #[serde(default = "yes")]
    sequences: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FastaArg {
    genome_id: u32,
    ids: Vec<u32>,
    /// "dna" or "protein"
    molecule: String,
    /// line width of the sequence (default 60)
    width: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FeatureArg {
    genome_id: u32,
    feature_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SearchArg {
    genome_id: u32,
    query: String,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GotoArg {
    genome_id: u32,
    query: String,
    #[serde(default)]
    current_record: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListArg {
    genome_id: u32,
    #[serde(default)]
    record: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportArg {
    genome_id: u32,
    path: String,
    #[serde(default)]
    ids: Option<Vec<u32>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeighborArg {
    genome_id: u32,
    record: u32,
    /// current feature, if any
    #[serde(default)]
    feature_id: Option<u32>,
    /// position used when no feature is given
    #[serde(default)]
    position: u64,
    /// +1 next, -1 previous
    direction: i8,
    #[serde(default)]
    hidden_kinds: Vec<String>,
    #[serde(default)]
    merge_genes: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddBamArg {
    genome_id: u32,
    path: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    min_mapq: Option<u8>,
    #[serde(default)]
    count_multimapping: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SampleArg {
    sample_id: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SampleRangeArg {
    sample_id: u32,
    record: u32,
    start: u64,
    end: u64,
    #[serde(default)]
    bins: Option<usize>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CountsArg {
    genome_id: u32,
    #[serde(default)]
    sample_ids: Option<Vec<u32>>,
    /// "auto", "unstranded", "forward", "reverse"
    #[serde(default)]
    library: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RescanArg {
    genome_id: u32,
    min_mapq: u8,
    count_multimapping: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct HomologyArg {
    /// queries from features of this genome …
    #[serde(default)]
    genome_id: Option<u32>,
    #[serde(default)]
    ids: Vec<u32>,
    /// … and/or pasted FASTA
    #[serde(default)]
    fasta: String,
    /// "protein", "dna" or "auto" (pasted sequences)
    molecule: String,
    /// genomes to search (empty = all open genomes)
    #[serde(default)]
    targets: Vec<u32>,
    #[serde(default)]
    evalue: Option<f64>,
    #[serde(default)]
    max_hits: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrimerBatchArg {
    genome_id: u32,
    ids: Vec<u32>,
    #[serde(default)]
    settings: Option<crate::primer::PrimerSettings>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct XlsxArg {
    sheet: String,
    headers: Vec<String>,
    rows: Vec<Vec<Value>>,
    #[serde(default)]
    path: String,
    /// further sheets: (name, headers, rows)
    #[serde(default)]
    more: Vec<(String, Vec<String>, Vec<Vec<Value>>)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckPrimersArg {
    genome_id: u32,
    oligos: Vec<String>,
    #[serde(default)]
    settings: Option<crate::primer::PrimerSettings>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PrimerArg {
    genome_id: u32,
    #[serde(default)]
    feature_id: Option<u32>,
    #[serde(default)]
    record: Option<u32>,
    #[serde(default)]
    start: Option<u64>,
    #[serde(default)]
    end: Option<u64>,
    #[serde(default)]
    settings: Option<crate::primer::PrimerSettings>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrackArg {
    #[serde(default)]
    genome_id: u32,
    #[serde(default)]
    track_id: u32,
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    text: Option<String>,
    #[serde(default)]
    record: usize,
    #[serde(default)]
    start: u64,
    #[serde(default)]
    end: u64,
    #[serde(default)]
    bins: Option<usize>,
}

fn track_summary(t: &crate::tracks::UserTrack) -> Value {
    use crate::tracks::TrackData;
    let (kind, count, min, max) = match &t.data {
        TrackData::Intervals { items } => ("intervals", items.iter().map(|r| r.len()).sum::<usize>(), 0.0, 0.0),
        TrackData::Signal { items, min, max } => ("signal", items.iter().map(|r| r.len()).sum::<usize>(), *min, *max),
        TrackData::Variants { items } => ("variants", items.len(), 0.0, 0.0),
    };
    json!({"id": t.id, "name": t.name, "path": t.path, "format": t.format, "kind": kind, "count": count, "min": min, "max": max, "unmatched": t.unmatched, "warnings": t.warnings})
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PredictArg {
    genome_id: u32,
    #[serde(default)]
    sample_ids: Vec<u32>,
    #[serde(default)]
    library: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EditArg {
    genome_id: u32,
    #[serde(default)]
    feature_id: Option<u32>,
    #[serde(default)]
    record: Option<u32>,
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    start: Option<u64>,
    #[serde(default)]
    end: Option<u64>,
    #[serde(default)]
    strand: Option<i8>,
    #[serde(default)]
    qualifiers: Option<Vec<(String, String)>>,
    #[serde(default)]
    path: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodonArg {
    genome_id: u32,
    #[serde(default)]
    genetic_code: Option<u8>,
    #[serde(default)]
    min_aa: Option<u32>,
    #[serde(default)]
    sample_ids: Vec<u32>,
    #[serde(default)]
    library: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MotifArg {
    genome_id: u32,
    #[serde(default)]
    pattern: String,
    /// aligned known sites: search with a matrix instead of a consensus
    #[serde(default)]
    sites: Vec<String>,
    #[serde(default)]
    min_score: Option<f64>,
    #[serde(default)]
    mismatches: Option<u32>,
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TranscriptsArg {
    genome_id: u32,
    sample_ids: Vec<u32>,
    /// per sample: index of its condition
    groups: Vec<usize>,
    conditions: usize,
    #[serde(default)]
    library: Option<String>,
    #[serde(default)]
    min_depth: Option<f64>,
    #[serde(default)]
    min_len: Option<u64>,
    #[serde(default)]
    limit: Option<usize>,
    #[serde(default)]
    genetic_code: Option<u8>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeArg {
    genome_id: u32,
    /// "builtin" (default) or "deseq2" (through R)
    #[serde(default)]
    method: Option<String>,
    sample_ids: Vec<u32>,
    /// condition of each sample: 0 = reference, 1 = compared, 2.. = the other conditions
    groups: Vec<usize>,
    /// batch, donor or pair of each sample (absent = no batch)
    #[serde(default)]
    batches: Vec<usize>,
    /// test |log2FC| above this value instead of "different from zero"
    #[serde(default)]
    lfc_threshold: f64,
    /// likelihood-ratio test of any difference among all the conditions
    #[serde(default)]
    lrt: bool,
    #[serde(default)]
    library: Option<String>,
    #[serde(default)]
    fdr: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ContigStatsArg {
    genome_id: u32,
    #[serde(default)]
    sample_ids: Vec<u32>,
}

#[derive(Deserialize)]
struct WriteTextArg {
    path: String,
    text: String,
}

#[derive(Deserialize)]
struct PathArg {
    path: String,
}

fn parse<T: for<'de> Deserialize<'de>>(args: Value) -> Result<T, String> {
    serde_json::from_value(args).map_err(|e| format!("invalid arguments: {}", e))
}

fn ok<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

const MAX_FEATURES: usize = 100_000;
const MAX_SEQUENCE: u64 = 4_000_000;
const MAX_FEATURE_SEQ: usize = 500_000;

impl State {
    /// Make `lg` the current state of its genome: variant effects and read counts follow the genes.
    fn install(&self, lg: Arc<LoadedGenome>, fid: Option<u32>) -> Value {
        let id = lg.id;
        self.genomes.lock().unwrap().insert(id, lg.clone());
        for (gid, t) in self.tracks.lock().unwrap().values_mut() {
            if *gid == id {
                if let crate::tracks::TrackData::Variants { items } = &t.data {
                    let mut items = items.clone();
                    crate::tracks::annotate(&mut items, &lg.genome, &lg.count_model);
                    let mut nt = (**t).clone();
                    nt.data = crate::tracks::TrackData::Variants { items };
                    *t = Arc::new(nt);
                }
            }
        }
        let list: Vec<Arc<Sample>> = self.samples.lock().unwrap().values().filter(|s| s.genome_id == id).cloned().collect();
        for smp in list {
            *smp.state.lock().unwrap() = bam::ScanState::Running;
            bam::spawn_scan(smp, lg.clone());
        }
        let (undo, redo) = self.history.lock().unwrap().get(&id).map_or((0, 0), |h| (h.0.len(), h.1.len()));
        json!({"genome": genome_info(&lg), "featureId": fid, "canUndo": undo > 0, "canRedo": redo > 0})
    }

    pub fn new() -> Self {
        Self::default()
    }

    fn get(&self, id: u32) -> Result<Arc<LoadedGenome>, String> {
        self.genomes
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("genome {} is not open", id))
    }

    fn sample(&self, id: u32) -> Result<Arc<Sample>, String> {
        self.samples
            .lock()
            .unwrap()
            .get(&id)
            .cloned()
            .ok_or_else(|| format!("sample {} is not open", id))
    }

    pub fn add_genome(&self, genome: Genome) -> GenomeInfo {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let lg = Arc::new(LoadedGenome::new(id, genome));
        let info = genome_info(&lg);
        self.genomes.lock().unwrap().insert(id, lg);
        info
    }

    pub fn open_path(&self, path: &str) -> Result<GenomeInfo, String> {
        let g = io::load_path(path)?;
        Ok(self.add_genome(g))
    }

    pub fn open_bytes(&self, name: &str, bytes: Vec<u8>) -> Result<GenomeInfo, String> {
        let g = io::load_bytes(name, name, bytes)?;
        Ok(self.add_genome(g))
    }

    /// Run a command by name.
    pub fn dispatch(&self, cmd: &str, args: Value) -> Result<Value, String> {
        match cmd {
            "open_path" => {
                let a: PathArg = parse(args)?;
                ok(self.open_path(&a.path)?)
            }
            "list_genomes" => {
                let map = self.genomes.lock().unwrap();
                let mut ids: Vec<u32> = map.keys().copied().collect();
                ids.sort_unstable();
                ok(ids.iter().map(|i| genome_info(&map[i])).collect::<Vec<_>>())
            }
            "close_genome" => {
                let a: GenomeArg = parse(args)?;
                self.genomes.lock().unwrap().remove(&a.genome_id);
                self.history.lock().unwrap().remove(&a.genome_id);
                self.samples.lock().unwrap().retain(|_, s| {
                    if s.genome_id == a.genome_id {
                        s.cancel();
                        false
                    } else {
                        true
                    }
                });
                Ok(Value::Null)
            }
            "genome_info" => {
                let a: GenomeArg = parse(args)?;
                ok(genome_info(&*self.get(a.genome_id)?))
            }
            "get_features" => {
                let a: RangeArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let idx = g.indexes.get(a.record as usize).ok_or("no such record")?;
                let mut ids = idx.query(a.start, a.end);
                let limit = a.limit.unwrap_or(MAX_FEATURES).min(MAX_FEATURES);
                let truncated = ids.len() > limit;
                ids.truncate(limit);
                let feats: Vec<FeatureLite> = ids
                    .iter()
                    .map(|&i| FeatureLite::from(&g.genome.features[i as usize]))
                    .collect();
                Ok(json!({ "features": feats, "truncated": truncated }))
            }
            "features_fasta" => {
                let a: FastaArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                features_fasta(&g, &a.ids, a.molecule == "protein", a.width.unwrap_or(60))
            }
            "get_feature" => {
                let a: FeatureArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                feature_detail(&g, a.feature_id)
            }
            "get_sequence" => {
                let a: RangeArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let r = g.genome.records.get(a.record as usize).ok_or("no such record")?;
                let end = a.end.min(r.sequence.len() as u64).min(a.start + MAX_SEQUENCE);
                let start = a.start.min(end);
                let s = &r.sequence[start as usize..end as usize];
                Ok(json!({ "start": start, "end": end, "seq": String::from_utf8_lossy(s) }))
            }
            "get_gc" => {
                let a: BinsArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let r = g.genome.records.get(a.record as usize).ok_or("no such record")?;
                let start = a.start.unwrap_or(0) as usize;
                let end = a.end.unwrap_or(r.length) as usize;
                let (gc, skew) = seq::gc_profile(&r.sequence, start, end, a.bins.min(10_000));
                let total = seq::gc_profile(&r.sequence, 0, r.sequence.len(), 1).0[0];
                Ok(json!({ "gc": gc, "skew": skew, "mean": total }))
            }
            "get_density" => {
                let a: BinsArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let r = g.genome.records.get(a.record as usize).ok_or("no such record")?;
                let bins = a.bins.clamp(1, 10_000);
                let mut fwd = vec![0u32; bins];
                let mut rev = vec![0u32; bins];
                let len = r.length.max(1);
                for &fid in &r.features {
                    let f = &g.genome.features[fid as usize];
                    if f.kind == "source" || f.has_child {
                        continue;
                    }
                    let mid = (f.location.min_start() + f.location.max_end()) / 2;
                    let b = ((mid as u128 * bins as u128 / len as u128) as usize).min(bins - 1);
                    if f.location.strand() == Strand::Reverse {
                        rev[b] += 1;
                    } else {
                        fwd[b] += 1;
                    }
                }
                Ok(json!({ "forward": fwd, "reverse": rev }))
            }
            "search" => {
                let a: SearchArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let hits = g.search.search(&g.genome, &a.query, a.limit.unwrap_or(50).min(1000));
                let out: Vec<Value> = hits
                    .into_iter()
                    .map(|h| {
                        let rec = &g.genome.records[h.record as usize];
                        json!({
                            "feature": h.feature.map(|i| FeatureLite::from(&g.genome.features[i as usize])),
                            "record": h.record,
                            "recordName": rec.name,
                            "recordLength": rec.length,
                            "field": h.field,
                            "text": h.text,
                            "score": h.score,
                        })
                    })
                    .collect();
                Ok(Value::Array(out))
            }
            "goto" => {
                let a: GotoArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                Ok(goto(&g, &a.query, a.current_record.unwrap_or(0)))
            }
            "list_features" => {
                let a: ListArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                ok(list_rows(&g, a.record))
            }
            "export_csv" => {
                let a: ExportArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let csv = features_csv(&g, a.ids.as_deref());
                std::fs::write(&a.path, csv).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                Ok(Value::Null)
            }
            "features_table" => {
                let a: TableArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let (bytes, n) = features_table(&g, &a.ids, &a.format, a.sequences)?;
                if a.path.is_empty() {
                    Ok(json!({ "count": n, "base64": encode_base64(&bytes) }))
                } else {
                    std::fs::write(&a.path, &bytes).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                    Ok(json!({ "count": n }))
                }
            }
            "features_csv" => {
                let a: ExportArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                Ok(Value::String(features_csv(&g, a.ids.as_deref())))
            }
            "neighbor_feature" => {
                let a: NeighborArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let ids = g.by_start.get(a.record as usize).ok_or("no such record")?;
                let ok_kind = |f: &Feature| {
                    !a.hidden_kinds.iter().any(|k| k == &f.kind)
                        && !(a.merge_genes && f.kind == "gene" && f.has_child)
                };
                let pos_of = |i: u32| g.genome.features[i as usize].location.min_start();
                let cur = a.feature_id.and_then(|fid| ids.iter().position(|&i| i == fid));
                let found = if a.direction >= 0 {
                    let from = match cur {
                        Some(c) => c + 1,
                        None => ids.partition_point(|&i| pos_of(i) <= a.position),
                    };
                    ids[from.min(ids.len())..]
                        .iter()
                        .find(|&&i| ok_kind(&g.genome.features[i as usize]))
                } else {
                    let to = match cur {
                        Some(c) => c,
                        None => ids.partition_point(|&i| pos_of(i) < a.position),
                    };
                    ids[..to]
                        .iter()
                        .rev()
                        .find(|&&i| ok_kind(&g.genome.features[i as usize]))
                };
                Ok(match found {
                    Some(&i) => serde_json::to_value(FeatureLite::from(&g.genome.features[i as usize]))
                        .map_err(|e| e.to_string())?,
                    None => Value::Null,
                })
            }
            "add_bam" => {
                let a: AddBamArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
                let mut s = Sample::open(id, a.genome_id, &a.path, &g.genome)?;
                if let Some(n) = a.name {
                    s.name = n;
                }
                {
                    let mut st = s.settings.lock().unwrap();
                    if let Some(q) = a.min_mapq {
                        st.min_mapq = q;
                    }
                    if let Some(m) = a.count_multimapping {
                        st.count_multimapping = m;
                    }
                }
                let s = Arc::new(s);
                self.samples.lock().unwrap().insert(id, s.clone());
                bam::spawn_scan(s.clone(), g);
                ok(s.info())
            }
            "list_samples" => {
                let a: GenomeArg = parse(args)?;
                let map = self.samples.lock().unwrap();
                let mut list: Vec<_> = map.values().filter(|s| s.genome_id == a.genome_id).map(|s| s.info()).collect();
                list.sort_by_key(|s| s.id);
                ok(list)
            }
            "remove_sample" => {
                let a: SampleArg = parse(args)?;
                if let Some(s) = self.samples.lock().unwrap().remove(&a.sample_id) {
                    s.cancel();
                }
                Ok(Value::Null)
            }
            "rescan_samples" => {
                let a: RescanArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let list: Vec<Arc<Sample>> = self.samples.lock().unwrap().values().filter(|s| s.genome_id == a.genome_id).cloned().collect();
                for s in list {
                    *s.settings.lock().unwrap() = ScanSettings { min_mapq: a.min_mapq, count_multimapping: a.count_multimapping };
                    *s.state.lock().unwrap() = bam::ScanState::Running;
                    bam::spawn_scan(s, g.clone());
                }
                Ok(Value::Null)
            }
            "get_coverage" => {
                let a: SampleRangeArg = parse(args)?;
                let s = self.sample(a.sample_id)?;
                let g = self.get(s.genome_id)?;
                let (fw, rv) = bam::coverage(&s, &g.genome, a.record as usize, a.start, a.end, a.bins.unwrap_or(500))?;
                Ok(json!({"forward": fw, "reverse": rv, "start": a.start, "end": a.end}))
            }
            "get_reads" => {
                let a: SampleRangeArg = parse(args)?;
                let s = self.sample(a.sample_id)?;
                let g = self.get(s.genome_id)?;
                if a.end.saturating_sub(a.start) > 50_000 {
                    return Err("region too wide to show reads".into());
                }
                let (reads, total) = bam::reads(&s, &g.genome, a.record as usize, a.start, a.end, a.limit.unwrap_or(4000))?;
                Ok(json!({"reads": reads, "total": total}))
            }
            "get_counts" => {
                let a: CountsArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let samples: Vec<Arc<Sample>> = {
                    let map = self.samples.lock().unwrap();
                    let mut v: Vec<Arc<Sample>> = match &a.sample_ids {
                        Some(ids) => ids.iter().filter_map(|i| map.get(i).cloned()).collect(),
                        None => map.values().filter(|s| s.genome_id == a.genome_id).cloned().collect(),
                    };
                    if a.sample_ids.is_none() {
                        v.sort_by_key(|s| s.id);
                    }
                    v
                };
                let want = a.library.as_deref().unwrap_or("auto");
                let mut cols = Vec::new();
                let mut anti = Vec::new();
                let mut infos = Vec::new();
                for s in &samples {
                    let Some(r) = s.result() else { continue };
                    let lib = Library::parse(want).unwrap_or(r.inferred_library);
                    let li = match lib { Library::Unstranded => 0, Library::Forward => 1, Library::Reverse => 2 };
                    cols.push(r.counts[li].clone());
                    // antisense: reads on the opposite strand of the gene (stranded libraries only)
                    anti.push(match lib { Library::Forward => Some(r.counts[2].clone()), Library::Reverse => Some(r.counts[1].clone()), Library::Unstranded => None });
                    infos.push(json!({"id": s.id, "name": s.name, "library": lib, "fragments": r.fragments, "stats": r.stats[li]}));
                }
                let features: Vec<Value> = g.count_model.features.iter().enumerate().map(|(i, &fid)| {
                    let f = &g.genome.features[fid as usize];
                    json!({"id": fid, "record": f.record, "label": bam::feature_label(f), "name": f.name, "kind": f.kind,
                           "product": f.qualifier("product").unwrap_or(""), "length": g.count_model.length[i], "also": g.count_model.also[i],
                           "start": f.location.min_start(), "end": f.location.max_end(), "strand": f.location.strand().as_i8()})
                }).collect();
                Ok(json!({"features": features, "samples": infos, "counts": cols, "antisense": anti}))
            }
            "differential_expression" => {
                let a: DeArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                if a.groups.len() != a.sample_ids.len() {
                    return Err("one group per sample is required".into());
                }
                let want = a.library.as_deref().unwrap_or("auto");
                let mut cols = Vec::new();
                let mut groups = Vec::new();
                for (k, id) in a.sample_ids.iter().enumerate() {
                    let s = self.sample(*id)?;
                    let r = s.result().ok_or_else(|| format!("{}: analysis not finished yet", s.name))?;
                    let lib = Library::parse(want).unwrap_or(r.inferred_library);
                    let li = match lib { Library::Unstranded => 0, Library::Forward => 1, Library::Reverse => 2 };
                    cols.push(r.counts[li].clone());
                    groups.push(a.groups[k]);
                }
                let features: Vec<u32> = g.count_model.features.clone();
                let batch = if a.batches.len() == groups.len() { a.batches } else { vec![0; groups.len()] };
                let design = crate::glm::Design {
                    counts: &cols,
                    cond: &groups,
                    batch: &batch,
                    fdr: a.fdr.unwrap_or(0.05),
                    lfc_threshold: a.lfc_threshold.max(0.0),
                    lrt: a.lrt,
                };
                let res = if a.method.as_deref() == Some("deseq2") {
                    crate::rbridge::deseq2(&design)?
                } else {
                    serde_json::to_value(crate::glm::run(&design)?).map_err(|e| e.to_string())?
                };
                Ok(json!({"featureIds": features, "result": res}))
            }
            "add_track" | "add_track_text" => {
                let a: TrackArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let (path, bytes) = if cmd == "add_track" {
                    let p = a.path.ok_or("path missing")?;
                    let b = std::fs::read(&p).map_err(|e| format!("cannot read '{}': {}", p, e))?;
                    (p, b)
                } else {
                    (a.name.unwrap_or_else(|| "track.bed".into()), a.text.unwrap_or_default().into_bytes())
                };
                let id = self.next_id.fetch_add(1, Ordering::SeqCst);
                let t = crate::tracks::load(id, &path, bytes, &g.genome, &g.count_model)?;
                let empty = match &t.data {
                    crate::tracks::TrackData::Intervals { items } => items.iter().all(|r| r.is_empty()),
                    crate::tracks::TrackData::Signal { items, .. } => items.iter().all(|r| r.is_empty()),
                    crate::tracks::TrackData::Variants { items } => items.is_empty(),
                };
                if empty {
                    return Err(if t.unmatched.is_empty() {
                        format!("no usable lines found in '{}'", t.name)
                    } else {
                        format!("the sequence names in '{}' ({}) do not match this genome", t.name, t.unmatched.iter().take(3).cloned().collect::<Vec<_>>().join(", "))
                    });
                }
                let sum = track_summary(&t);
                self.tracks.lock().unwrap().insert(id, (a.genome_id, Arc::new(t)));
                Ok(sum)
            }
            "list_tracks" => {
                let a: TrackArg = parse(args)?;
                let mut v: Vec<Value> = self.tracks.lock().unwrap().values().filter(|(gid, _)| *gid == a.genome_id).map(|(_, t)| track_summary(t)).collect();
                v.sort_by_key(|x| x["id"].as_u64());
                Ok(Value::Array(v))
            }
            "remove_track" => {
                let a: TrackArg = parse(args)?;
                self.tracks.lock().unwrap().remove(&a.track_id);
                Ok(Value::Null)
            }
            "track_region" => {
                use crate::tracks::TrackData;
                let a: TrackArg = parse(args)?;
                let t = self.tracks.lock().unwrap().get(&a.track_id).map(|x| x.1.clone()).ok_or("track not loaded")?;
                let (s0, e0) = (a.start, a.end.max(a.start + 1));
                Ok(match &t.data {
                    TrackData::Intervals { items } => {
                        let list: Vec<&crate::tracks::Interval> = items.get(a.record).map(|r| r.iter().filter(|x| x.end > s0 && x.start < e0).take(5000).collect()).unwrap_or_default();
                        json!({"kind": "intervals", "items": list})
                    }
                    TrackData::Signal { items, .. } => {
                        // most extreme value per bin (largest in absolute value, sign kept), so peaks and dips stay visible when zoomed out
                        let bins = a.bins.unwrap_or(1000).clamp(10, 4000);
                        let mut out: Vec<Option<f64>> = vec![None; bins];
                        let w = (e0 - s0) as f64 / bins as f64;
                        if let Some(r) = items.get(a.record) {
                            let first = r.partition_point(|x| x.1 <= s0);
                            for x in &r[first..] {
                                if x.0 >= e0 {
                                    break;
                                }
                                let b0 = ((x.0.max(s0) - s0) as f64 / w) as usize;
                                let b1 = (((x.1.min(e0) - s0) as f64 / w).ceil() as usize).min(bins);
                                for o in out.iter_mut().take(b1.max(b0 + 1)).skip(b0) {
                                    *o = Some(o.map_or(x.2, |p| if x.2.abs() > p.abs() { x.2 } else { p }));
                                }
                            }
                        }
                        json!({"kind": "signal", "bins": out})
                    }
                    TrackData::Variants { items } => {
                        let list: Vec<&crate::tracks::Variant> = items.iter().filter(|v| v.record == a.record && v.pos + v.reference.len() as u64 > s0 && v.pos < e0).take(5000).collect();
                        json!({"kind": "variants", "items": list})
                    }
                })
            }
            "list_variants" => {
                let a: TrackArg = parse(args)?;
                let t = self.tracks.lock().unwrap().get(&a.track_id).map(|x| x.1.clone()).ok_or("track not loaded")?;
                match &t.data {
                    crate::tracks::TrackData::Variants { items } => Ok(json!({"items": items.iter().take(50_000).collect::<Vec<_>>(), "total": items.len()})),
                    _ => Err("not a variant track".into()),
                }
            }
            "predict_elements" => {
                let a: PredictArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let want = a.library.as_deref().unwrap_or("auto");
                let held: Vec<_> = a.sample_ids.iter().filter_map(|id| self.sample(*id).ok()?.result()).collect();
                let cols: Vec<crate::transcripts::SampleCov> = held
                    .iter()
                    .map(|r| crate::transcripts::SampleCov {
                        coverage: &r.coverage,
                        library: Library::parse(want).unwrap_or(r.inferred_library),
                        fragments: r.fragments,
                        group: 0,
                    })
                    .collect();
                let p = crate::predict::predict(&g.genome, &g.count_model, &cols);
                Ok(serde_json::to_value(p).map_err(|e| e.to_string())?)
            }
            "add_feature" | "update_feature" | "delete_feature" => {
                let a: EditArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let (ng, fid) = match cmd {
                    "add_feature" => {
                        let (ng, id) = crate::edit::add_feature(
                            &g.genome,
                            a.record.ok_or("record missing")? as usize,
                            a.kind.as_deref().unwrap_or("misc_feature"),
                            a.start.ok_or("start missing")?,
                            a.end.ok_or("end missing")?,
                            a.strand.unwrap_or(1),
                            a.qualifiers.unwrap_or_default(),
                        )?;
                        (ng, Some(id))
                    }
                    "update_feature" => {
                        let range = match (a.start, a.end) {
                            (Some(s), Some(e)) => Some((s, e, a.strand.unwrap_or(1))),
                            _ => None,
                        };
                        let (ng, id) = crate::edit::update_feature(&g.genome, a.feature_id.ok_or("feature missing")?, a.kind.as_deref(), range, a.qualifiers)?;
                        (ng, Some(id))
                    }
                    _ => (crate::edit::delete_feature(&g.genome, a.feature_id.ok_or("feature missing")?)?, None),
                };
                let lg = Arc::new(LoadedGenome::new(a.genome_id, ng));
                {
                    let mut h = self.history.lock().unwrap();
                    let e = h.entry(a.genome_id).or_default();
                    e.0.push(g.clone());
                    if e.0.len() > 50 {
                        e.0.remove(0);
                    }
                    e.1.clear();
                }
                Ok(self.install(lg, fid))
            }
            "undo_edit" | "redo_edit" => {
                let a: GenomeArg = parse(args)?;
                let now = self.get(a.genome_id)?;
                let lg = {
                    let mut h = self.history.lock().unwrap();
                    let e = h.entry(a.genome_id).or_default();
                    let (from, to) = if cmd == "undo_edit" { (&mut e.0, &mut e.1) } else { (&mut e.1, &mut e.0) };
                    let lg = from.pop().ok_or(if cmd == "undo_edit" { "nothing to undo" } else { "nothing to redo" })?;
                    to.push(now);
                    lg
                };
                Ok(self.install(lg, None))
            }
            "genome_summary" => {
                let a: GenomeArg = parse(args)?;
                Ok(genome_summary(&*self.get(a.genome_id)?))
            }
            "export_set" => {
                let a: ExportSetArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let (text, count) = export_set(&g, &a)?;
                match a.path {
                    Some(p) if !p.is_empty() => {
                        std::fs::write(&p, text).map_err(|e| format!("cannot write '{}': {}", p, e))?;
                        Ok(json!({ "count": count }))
                    }
                    _ => Ok(json!({ "text": text, "count": count })),
                }
            }
            "db_search" => {
                let a: DbSearchArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let other = match a.target_genome {
                    Some(id) => Some(self.get(id)?),
                    None => None,
                };
                let p = &self.search;
                if p.running.swap(true, Ordering::SeqCst) {
                    return Err("another search is running: wait for it or stop it".into());
                }
                p.done.store(0, Ordering::SeqCst);
                p.total.store(0, Ordering::SeqCst);
                p.stop.store(false, Ordering::SeqCst);
                let r = db_search(&g, &a, other.as_deref(), p);
                p.running.store(false, Ordering::SeqCst);
                r
            }
            "db_search_progress" => {
                let p = &self.search;
                Ok(json!({ "running": p.running.load(Ordering::SeqCst), "done": p.done.load(Ordering::SeqCst), "total": p.total.load(Ordering::SeqCst) }))
            }
            "db_search_stop" => {
                self.search.stop.store(true, Ordering::SeqCst);
                Ok(Value::Null)
            }
            "cpu_count" => Ok(json!(std::thread::available_parallelism().map_or(2, |x| x.get()))),
            "db_files" => Ok(crate::dbfiles::list(&self.downloads)),
            "db_remote" => {
                let id = args.get("id").and_then(|v| v.as_str()).ok_or("missing id")?.to_string();
                crate::dbfiles::remote(&id)
            }
            "db_download" => {
                let id = args.get("id").and_then(|v| v.as_str()).ok_or("missing id")?.to_string();
                crate::dbfiles::start(&self.downloads, &id)
            }
            "db_download_stop" => {
                let id = args.get("id").and_then(|v| v.as_str()).ok_or("missing id")?.to_string();
                crate::dbfiles::stop(&self.downloads, &id);
                Ok(Value::Null)
            }
            "export_genbank" => {
                let a: EditArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let text = crate::edit::genbank(&g.genome, today());
                match a.path {
                    Some(p) if !p.is_empty() => {
                        std::fs::write(&p, text).map_err(|e| format!("cannot write '{}': {}", p, e))?;
                        Ok(Value::Null)
                    }
                    _ => Ok(Value::String(text)),
                }
            }
            "codon_usage" => {
                let a: CodonArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                Ok(serde_json::to_value(crate::codons::codon_usage(&g.genome, &g.count_model, a.genetic_code.unwrap_or(11))).map_err(|e| e.to_string())?)
            }
            "find_orfs" => {
                let a: CodonArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let want = a.library.as_deref().unwrap_or("auto");
                let held: Vec<_> = a.sample_ids.iter().filter_map(|id| self.sample(*id).ok()?.result()).collect();
                let cols: Vec<crate::transcripts::SampleCov> = held
                    .iter()
                    .map(|r| crate::transcripts::SampleCov { coverage: &r.coverage, library: Library::parse(want).unwrap_or(r.inferred_library), fragments: r.fragments, group: 0 })
                    .filter(|c| c.library != Library::Unstranded)
                    .collect();
                let r = crate::codons::find_orfs(&g.genome, &g.count_model, a.genetic_code.unwrap_or(11), a.min_aa.unwrap_or(80).max(20), &cols, 3000);
                Ok(serde_json::to_value(r).map_err(|e| e.to_string())?)
            }
            "motif_search" => {
                let a: MotifArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                if !a.sites.is_empty() {
                    let (hits, total, consensus) = crate::predict::matrix_search(&g.genome, &g.count_model, &a.sites, a.min_score.unwrap_or(80.0), a.limit.unwrap_or(2000))?;
                    return Ok(json!({"hits": hits, "total": total, "consensus": consensus, "sites": a.sites.len()}));
                }
                let (hits, total) = crate::predict::motif_search(&g.genome, &g.count_model, &a.pattern, a.mismatches.unwrap_or(0).min(4), a.limit.unwrap_or(2000))?;
                Ok(json!({"hits": hits, "total": total}))
            }
            "r_status" => Ok(serde_json::to_value(crate::rbridge::status()).map_err(|e| e.to_string())?),
            "find_transcripts" => {
                let a: TranscriptsArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                if a.groups.len() != a.sample_ids.len() {
                    return Err("one group per sample is required".into());
                }
                let want = a.library.as_deref().unwrap_or("auto");
                let mut held = Vec::new();
                for id in &a.sample_ids {
                    let s = self.sample(*id)?;
                    let r = s.result().ok_or_else(|| format!("{}: analysis not finished yet", s.name))?;
                    held.push(r);
                }
                let cols: Vec<crate::transcripts::SampleCov> = held
                    .iter()
                    .enumerate()
                    .map(|(k, r)| crate::transcripts::SampleCov {
                        coverage: &r.coverage,
                        library: Library::parse(want).unwrap_or(r.inferred_library),
                        fragments: r.fragments,
                        group: a.groups[k],
                    })
                    .collect();
                let params = crate::transcripts::Params {
                    min_depth: a.min_depth,
                    min_len: a.min_len.unwrap_or(100),
                    limit: a.limit.unwrap_or(3000),
                    conditions: a.conditions,
                    genetic_code: a.genetic_code.unwrap_or(11),
                };
                let res = crate::transcripts::find(&g.genome, &g.count_model, &cols, &params)?;
                Ok(serde_json::to_value(res).map_err(|e| e.to_string())?)
            }
            "contig_stats" => {
                let a: ContigStatsArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let samples: Vec<Arc<Sample>> = a.sample_ids.iter().filter_map(|i| self.sample(*i).ok()).collect();
                let mut rows = Vec::new();
                for (ri, r) in g.genome.records.iter().enumerate() {
                    let gc = if r.sequence.is_empty() { None } else { Some(seq::gc_profile(&r.sequence, 0, r.sequence.len(), 1).0[0]) };
                    let mut genes = 0usize;
                    let mut cds = 0usize;
                    let mut rnas = 0usize;
                    let mut pseudo = 0usize;
                    for &fid in &r.features {
                        let f = &g.genome.features[fid as usize];
                        match f.kind.as_str() {
                            "CDS" => cds += 1,
                            "rRNA" | "tRNA" | "ncRNA" | "tmRNA" | "misc_RNA" => rnas += 1,
                            "gene" => genes += 1,
                            _ => {}
                        }
                        if f.is_pseudo() && f.kind == "gene" {
                            pseudo += 1;
                        }
                    }
                    // mean depth per sample from the coverage summary
                    let depth: Vec<Option<f64>> = samples
                        .iter()
                        .map(|s| {
                            let res = s.result()?;
                            let (fw, rv) = res.coverage.get(ri)?;
                            let tot: u64 = fw.iter().chain(rv.iter()).map(|&x| x as u64).sum();
                            Some(tot as f64 / r.length.max(1) as f64)
                        })
                        .collect();
                    rows.push(json!({"index": ri, "name": r.name, "definition": r.definition, "length": r.length, "circular": r.circular,
                                     "gc": gc, "genes": genes, "cds": cds, "rnas": rnas, "pseudo": pseudo, "depth": depth}));
                }
                Ok(Value::Array(rows))
            }
            "export_saf" => {
                let a: ExportArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                std::fs::write(&a.path, bam::saf(&g.genome, &g.count_model)).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                Ok(Value::Null)
            }
            "design_primers" => {
                let a: PrimerArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let (record, start, end) = match a.feature_id {
                    Some(fid) => {
                        let f = g.genome.features.get(fid as usize).ok_or("no such feature")?;
                        (f.record as usize, f.location.min_start(), f.location.max_end())
                    }
                    None => (a.record.unwrap_or(0) as usize, a.start.unwrap_or(0), a.end.unwrap_or(0)),
                };
                let settings = a.settings.unwrap_or_default();
                let pairs = crate::primer::design(&g.genome, record, start, end, &settings)?;
                Ok(json!({"record": record, "start": start, "end": end, "pairs": pairs}))
            }
            "check_primers" => {
                // Tm, structures, sites and products of primers the user already has
                let a: CheckPrimersArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let clean = |s: &str| -> Vec<u8> { s.chars().filter(|c| !c.is_whitespace() && *c != '-').map(|c| c.to_ascii_uppercase()).collect::<String>().replace("5'", "").replace("3'", "").replace('U', "T").into_bytes() };
                let oligos: Vec<Vec<u8>> = a.oligos.iter().map(|s| clean(s)).filter(|v| !v.is_empty()).collect();
                let c = crate::primer::check(&g.genome, &oligos, &a.settings.unwrap_or_default())?;
                serde_json::to_value(c).map_err(|e| e.to_string())
            }
            "homology_search" => {
                let a: HomologyArg = parse(args)?;
                let targets: Vec<Arc<LoadedGenome>> = {
                    let map = self.genomes.lock().unwrap();
                    let mut ids: Vec<u32> = if a.targets.is_empty() { map.keys().copied().collect() } else { a.targets.clone() };
                    ids.sort();
                    ids.iter().filter_map(|id| map.get(id).cloned()).collect()
                };
                if targets.is_empty() {
                    return Err("no genome to search: open one first".into());
                }
                let source = match a.genome_id {
                    Some(id) => Some(self.get(id)?),
                    None => None,
                };
                homology_search(source.as_deref(), &a, &targets)
            }
            "design_primers_batch" => {
                // best qPCR pair for each gene (the same design as for one gene)
                let a: PrimerBatchArg = parse(args)?;
                let g = self.get(a.genome_id)?;
                let settings = crate::primer::PrimerSettings { results: 1, ..a.settings.unwrap_or_default() };
                let ids: Vec<u32> = a.ids.into_iter().filter(|&i| (i as usize) < g.genome.features.len()).take(2000).collect();
                let one = |fid: u32| {
                    let f = &g.genome.features[fid as usize];
                    let label = f.qualifier("locus_tag").map(str::to_string).unwrap_or_else(|| f.name.clone());
                    let res = crate::primer::design(&g.genome, f.record as usize, f.location.min_start(), f.location.max_end(), &settings);
                    let (pair, error) = match res {
                        Ok(p) if !p.is_empty() => (serde_json::to_value(&p[0]).unwrap_or(Value::Null), Value::Null),
                        Ok(_) => (Value::Null, json!("no primer pair meets the conditions for this gene")),
                        Err(e) => (Value::Null, json!(e)),
                    };
                    json!({
                        "id": fid, "label": label, "gene": f.qualifier("gene").unwrap_or(""),
                        "product": f.qualifier("product").unwrap_or(""), "record": f.record,
                        "start": f.location.min_start(), "end": f.location.max_end(), "pair": pair, "error": error,
                    })
                };
                // several genes at a time
                let next = std::sync::atomic::AtomicUsize::new(0);
                let done = Mutex::new(vec![Value::Null; ids.len()]);
                std::thread::scope(|sc| {
                    for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(8) {
                        sc.spawn(|| loop {
                            let k = next.fetch_add(1, Ordering::SeqCst);
                            let Some(&id) = ids.get(k) else { break };
                            let v = one(id);
                            done.lock().unwrap()[k] = v;
                        });
                    }
                });
                let out = done.into_inner().unwrap();
                Ok(Value::Array(out))
            }
            "write_xlsx" => {
                // any table from the interface as an Excel workbook
                let a: XlsxArg = parse(args)?;
                let mut sheets = vec![(a.sheet, a.headers, a.rows)];
                sheets.extend(a.more);
                let bytes = xlsx_workbook(&sheets)?;
                if a.path.is_empty() {
                    Ok(json!({ "base64": encode_base64(&bytes) }))
                } else {
                    std::fs::write(&a.path, &bytes).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                    Ok(Value::Null)
                }
            }
            "read_text" => {
                let a: PathArg = parse(args)?;
                let meta = std::fs::metadata(&a.path).map_err(|e| format!("cannot read '{}': {}", a.path, e))?;
                if meta.len() > 20_000_000 {
                    return Err("file too large".into());
                }
                let t = std::fs::read_to_string(&a.path).map_err(|e| format!("cannot read '{}': {}", a.path, e))?;
                Ok(Value::String(t))
            }
            "file_exists" => {
                let a: PathArg = parse(args)?;
                Ok(Value::Bool(std::path::Path::new(&a.path).is_file()))
            }
            "write_text" => {
                let a: WriteTextArg = parse(args)?;
                std::fs::write(&a.path, a.text).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                Ok(Value::Null)
            }
            "write_base64" => {
                // binary files from the interface (PNG figures); `text` holds base64
                let a: WriteTextArg = parse(args)?;
                let bytes = decode_base64(&a.text).ok_or("invalid image data")?;
                std::fs::write(&a.path, bytes).map_err(|e| format!("cannot write '{}': {}", a.path, e))?;
                Ok(Value::Null)
            }
            "genetic_codes" => Ok(json!(seq::GENETIC_CODES
                .iter()
                .map(|c| json!({"id": c.0, "name": c.1, "aas": c.2, "starts": c.3}))
                .collect::<Vec<_>>())),
            other => Err(format!("unknown command '{}'", other)),
        }
    }
}

pub fn genome_info(g: &LoadedGenome) -> GenomeInfo {
    let gen = &g.genome;
    let mut kinds: HashMap<&str, usize> = HashMap::new();
    for f in &gen.features {
        *kinds.entry(f.kind.as_str()).or_default() += 1;
    }
    let mut kinds: Vec<(String, usize)> = kinds.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    GenomeInfo {
        id: g.id,
        name: gen.name.clone(),
        path: gen.path.clone(),
        format: gen.format,
        records: gen
            .records
            .iter()
            .enumerate()
            .map(|(i, r)| RecordInfo {
                index: i as u32,
                name: r.name.clone(),
                accession: r.accession.clone(),
                definition: r.definition.clone(),
                organism: r.organism.clone(),
                length: r.length,
                circular: r.circular,
                has_sequence: !r.sequence.is_empty(),
                feature_count: r.features.len(),
            })
            .collect(),
        feature_count: gen.features.len(),
        total_length: gen.records.iter().map(|r| r.length).sum(),
        kinds,
        warnings: gen.warnings.clone(),
    }
}

fn transl_table(f: &Feature) -> u8 {
    f.qualifier("transl_table")
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(11)
}

/// Protein of a feature: the annotated /translation when present (checked
/// against the computed one), otherwise translated from the DNA with the
/// feature's genetic code. Returns (protein, source, annotated differs from computed).
fn feature_protein(f: &Feature, nt: &[u8]) -> (String, &'static str, bool) {
    let annotated = f.qualifier("translation").map(|s| s.replace(char::is_whitespace, ""));
    if f.kind == "CDS" {
        let computed = if !nt.is_empty() {
            let cs: usize = f.qualifier("codon_start").and_then(|v| v.trim().parse().ok()).unwrap_or(1);
            let offset = cs.saturating_sub(1).min(nt.len());
            let first_is_start = !f.location.partial5 && offset == 0;
            let mut p = seq::translate(&nt[offset..], transl_table(f), first_is_start);
            if p.last() == Some(&b'*') {
                p.pop();
            }
            Some(String::from_utf8_lossy(&p).into_owned())
        } else {
            None
        };
        return match (annotated, computed) {
            (Some(a), Some(c)) => {
                // (a /transl_except, such as selenocysteine, is a legitimate difference)
                let differs = a != c && !f.is_pseudo() && !f.has_qualifier("transl_except");
                (a, "annotation", differs)
            }
            (Some(a), None) => (a, "annotation", false),
            (None, Some(c)) => (c, "computed", false),
            _ => (String::new(), "", false),
        };
    }
    match annotated {
        Some(a) => (a, "annotation", false),
        None => (String::new(), "", false),
    }
}

/// Multi-FASTA of several features, nucleotides (as on the coding strand,
/// joins spliced) or proteins (CDS only). Header: >locus_tag gene product [contig:start-end(strand)]
fn features_fasta(g: &LoadedGenome, ids: &[u32], protein: bool, width: usize) -> Result<Value, String> {
    let width = width.clamp(10, 1000);
    let mut out = String::new();
    let (mut written, mut skipped) = (0usize, Vec::<String>::new());
    for &id in ids.iter().take(100_000) {
        let Some(f) = g.genome.features.get(id as usize) else { continue };
        let rec = &g.genome.records[f.record as usize];
        let locus = f.qualifier("locus_tag").map(str::trim).filter(|s| !s.is_empty());
        let label = locus.map(str::to_string).unwrap_or_else(|| if f.name.is_empty() { format!("{}_{}", f.kind, id + 1) } else { f.name.replace(' ', "_") });
        let nt = if rec.sequence.is_empty() { Vec::new() } else { seq::extract(&rec.sequence, &f.location) };
        let body: String = if protein {
            let (p, _, _) = feature_protein(f, &nt);
            if p.is_empty() {
                skipped.push(label);
                continue;
            }
            p
        } else {
            if nt.is_empty() {
                skipped.push(label);
                continue;
            }
            String::from_utf8_lossy(&nt).into_owned()
        };
        let mut header = format!(">{label}");
        if let Some(gene) = f.qualifier("gene").map(str::trim).filter(|n| !n.is_empty() && Some(*n) != locus) {
            header.push(' ');
            header.push_str(gene);
        }
        if let Some(p) = f.qualifier("product") {
            header.push(' ');
            header.push_str(p.trim());
        }
        let strand = if f.location.strand() == crate::model::Strand::Reverse { '-' } else { '+' };
        header.push_str(&format!(" [{}:{}-{}({strand})]", rec.name, f.location.min_start() + 1, f.location.max_end()));
        out.push_str(&header);
        out.push('\n');
        for chunk in body.as_bytes().chunks(width) {
            out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
            out.push('\n');
        }
        written += 1;
    }
    Ok(json!({ "fasta": out, "count": written, "skipped": skipped }))
}

fn feature_detail(g: &LoadedGenome, id: u32) -> Result<Value, String> {
    let f = g
        .genome
        .features
        .get(id as usize)
        .ok_or("no such feature")?;
    let rec = &g.genome.records[f.record as usize];
    let mut nt = Vec::new();
    if !rec.sequence.is_empty() {
        nt = seq::extract(&rec.sequence, &f.location);
    }
    let (protein, protein_source, computed_differs) = feature_protein(f, &nt);
    let nt_len = nt.len();
    let truncated = nt_len > MAX_FEATURE_SEQ;
    nt.truncate(MAX_FEATURE_SEQ);
    Ok(json!({
        "feature": FeatureLite::from(f),
        "recordName": rec.name,
        "location": f.location_text,
        "qualifiers": f.qualifiers,
        "length": f.location.spliced_len(),
        "nucleotides": String::from_utf8_lossy(&nt),
        "nucleotidesTruncated": truncated,
        "protein": protein,
        "proteinSource": protein_source,
        "translationDiffers": computed_differs,
        "translTable": transl_table(f),
        "hasRemote": f.location.has_remote,
    }))
}

/// Parse "contig:1,000-2,000", "contig:1000..2000", "1000-2000", "contig"
/// or fall back to search.
fn goto(g: &LoadedGenome, query: &str, current: u32) -> Value {
    let q = query.trim();
    let gen = &g.genome;
    let find_record = |name: &str| -> Option<usize> {
        let lname = name.to_lowercase();
        gen.records.iter().position(|r| r.name.to_lowercase() == lname)
            .or_else(|| gen.records.iter().position(|r| r.accession.to_lowercase() == lname || r.version.to_lowercase() == lname))
    };
    let parse_range = |s: &str| -> Option<(u64, u64)> {
        let s = s.replace([',', '_', ' '], "");
        let (a, b) = if let Some((a, b)) = s.split_once("..") {
            (a.to_string(), b.to_string())
        } else if let Some((a, b)) = s.split_once('-') {
            (a.to_string(), b.to_string())
        } else {
            let p: u64 = s.parse().ok()?;
            return Some((p.saturating_sub(50).max(1), p + 50));
        };
        let a: u64 = a.parse().ok()?;
        let b: u64 = b.parse().ok()?;
        Some((a.min(b), a.max(b)))
    };
    let mk = |rec: usize, a: u64, b: u64| {
        let len = gen.records[rec].length;
        let start = a.saturating_sub(1).min(len.saturating_sub(1));
        let end = b.min(len).max(start + 1);
        json!({"type": "locus", "record": rec, "start": start, "end": end})
    };
    if let Some((name, range)) = q.rsplit_once(':') {
        if let (Some(ri), Some((a, b))) = (find_record(name), parse_range(range)) {
            return mk(ri, a, b);
        }
    }
    if let Some((a, b)) = parse_range(q) {
        if (current as usize) < gen.records.len() {
            return mk(current as usize, a, b);
        }
    }
    if let Some(ri) = find_record(q) {
        return json!({"type": "locus", "record": ri, "start": 0, "end": gen.records[ri].length});
    }
    let hits = g.search.search(gen, q, 1);
    if let Some(h) = hits.first() {
        if let Some(fid) = h.feature {
            let f = &gen.features[fid as usize];
            return json!({"type": "feature", "record": f.record, "start": f.location.min_start(),
                          "end": f.location.max_end(), "featureId": fid});
        }
        return json!({"type": "locus", "record": h.record, "start": 0,
                      "end": gen.records[h.record as usize].length});
    }
    Value::Null
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: u32,
    record: u32,
    kind: String,
    name: String,
    gene: String,
    locus_tag: String,
    product: String,
    start: u64,
    end: u64,
    strand: i8,
    length: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pseudo: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_child: bool,
}

fn list_rows(g: &LoadedGenome, record: Option<u32>) -> Vec<Row> {
    g.genome
        .features
        .iter()
        .filter(|f| f.kind != "source")
        .filter(|f| record.map(|r| f.record == r).unwrap_or(true))
        .map(|f| Row {
            id: f.id,
            record: f.record,
            kind: f.kind.clone(),
            name: f.name.clone(),
            gene: f.qualifier("gene").or(f.qualifier("Name")).unwrap_or("").to_string(),
            locus_tag: f.qualifier("locus_tag").or(f.qualifier("ID")).unwrap_or("").to_string(),
            product: f.qualifier("product").unwrap_or("").to_string(),
            start: f.location.min_start(),
            end: f.location.max_end(),
            strand: f.location.strand().as_i8(),
            length: f.location.spliced_len(),
            pseudo: f.is_pseudo(),
            has_child: f.has_child,
        })
        .collect()
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn features_csv(g: &LoadedGenome, ids: Option<&[u32]>) -> String {
    let mut out = String::from("record,type,locus_tag,gene,product,start,end,strand,length,pseudo,location\n");
    let gen = &g.genome;
    let mut push = |f: &Feature| {
        let rec = &gen.records[f.record as usize];
        let strand = match f.location.strand() {
            Strand::Forward => "+",
            Strand::Reverse => "-",
            Strand::Unknown => ".",
        };
        let row = [
            csv_field(&rec.name),
            csv_field(&f.kind),
            csv_field(f.qualifier("locus_tag").unwrap_or("")),
            csv_field(f.qualifier("gene").unwrap_or("")),
            csv_field(f.qualifier("product").unwrap_or("")),
            (f.location.min_start() + 1).to_string(),
            f.location.max_end().to_string(),
            strand.to_string(),
            f.location.spliced_len().to_string(),
            if f.is_pseudo() { "yes".into() } else { "".into() },
            csv_field(&f.location_text),
        ];
        out.push_str(&row.join(","));
        out.push('\n');
    };
    match ids {
        Some(ids) => {
            for &i in ids {
                if let Some(f) = gen.features.get(i as usize) {
                    push(f);
                }
            }
        }
        None => {
            for f in gen.features.iter().filter(|f| f.kind != "source") {
                push(f);
            }
        }
    }
    out
}

const TABLE_COLUMNS: [&str; 19] = [
    "Locus tag", "Gene", "Product", "Contig", "Type", "Start", "End", "Strand", "Length (nt)", "Protein length (aa)",
    "Pseudo", "Old locus tag", "Protein ID", "EC number", "db_xref", "Note", "Location", "DNA sequence", "Protein sequence",
];

/// Table of features (one row each) with their annotation and sequences,
/// as an Excel workbook or CSV/TSV text. Returns (file bytes, rows).
pub fn features_table(g: &LoadedGenome, ids: &[u32], format: &str, sequences: bool) -> Result<(Vec<u8>, usize), String> {
    let gen = &g.genome;
    let cols = if sequences { TABLE_COLUMNS.len() } else { TABLE_COLUMNS.len() - 2 };
    let mut rows: Vec<Vec<String>> = Vec::new();
    for &id in ids.iter().take(200_000) {
        let Some(f) = gen.features.get(id as usize) else { continue };
        let rec = &gen.records[f.record as usize];
        let all = |k: &str| f.qualifiers.iter().filter(|(q, _)| q == k).map(|(_, v)| v.trim()).collect::<Vec<_>>().join("; ");
        let strand = match f.location.strand() {
            Strand::Forward => "+",
            Strand::Reverse => "-",
            Strand::Unknown => ".",
        };
        let nt = if rec.sequence.is_empty() { Vec::new() } else { seq::extract(&rec.sequence, &f.location) };
        let (prot, _, _) = feature_protein(f, &nt);
        let mut row = vec![
            all("locus_tag"),
            all("gene"),
            all("product"),
            rec.name.clone(),
            f.kind.clone(),
            (f.location.min_start() + 1).to_string(),
            f.location.max_end().to_string(),
            strand.to_string(),
            f.location.spliced_len().to_string(),
            if prot.is_empty() { String::new() } else { prot.trim_end_matches('*').len().to_string() },
            if f.is_pseudo() { "yes".into() } else { String::new() },
            all("old_locus_tag"),
            all("protein_id"),
            all("EC_number"),
            all("db_xref"),
            all("note"),
            f.location_text.clone(),
        ];
        if sequences {
            row.push(String::from_utf8_lossy(&nt).into_owned());
            row.push(prot);
        }
        rows.push(row);
    }
    let n = rows.len();
    match format {
        "csv" | "tsv" => {
            let sep = if format == "tsv" { "\t" } else { "," };
            let field = |v: &str| -> String {
                if format == "tsv" {
                    v.replace(['\t', '\n', '\r'], " ")
                } else {
                    csv_field(v)
                }
            };
            let mut out = String::new();
            out.push_str(&TABLE_COLUMNS[..cols].iter().map(|c| field(c)).collect::<Vec<_>>().join(sep));
            out.push('\n');
            for r in &rows {
                out.push_str(&r.iter().map(|c| field(c)).collect::<Vec<_>>().join(sep));
                out.push('\n');
            }
            Ok((out.into_bytes(), n))
        }
        "xlsx" => {
            use rust_xlsxwriter::{Format, Workbook};
            let mut wb = Workbook::new();
            let ws = wb.add_worksheet();
            ws.set_name("Genes").map_err(|e| e.to_string())?;
            let bold = Format::new().set_bold();
            let mono = Format::new().set_font_name("Consolas");
            for (c, h) in TABLE_COLUMNS[..cols].iter().enumerate() {
                ws.write_string_with_format(0, c as u16, *h, &bold).map_err(|e| e.to_string())?;
            }
            const NUMERIC: [usize; 4] = [5, 6, 8, 9];
            for (i, r) in rows.iter().enumerate() {
                let row = (i + 1) as u32;
                for (c, v) in r.iter().enumerate() {
                    if v.is_empty() {
                        continue;
                    }
                    let col = c as u16;
                    if NUMERIC.contains(&c) {
                        if let Ok(x) = v.parse::<f64>() {
                            ws.write_number(row, col, x).map_err(|e| e.to_string())?;
                            continue;
                        }
                    }
                    if c >= 17 {
                        // an Excel cell holds at most 32,767 characters
                        let text = if v.len() > 32_767 { format!("(too long for one Excel cell: {} letters; use the FASTA export)", v.len()) } else { v.clone() };
                        ws.write_string_with_format(row, col, &text, &mono).map_err(|e| e.to_string())?;
                    } else {
                        ws.write_string(row, col, v).map_err(|e| e.to_string())?;
                    }
                }
            }
            let widths = [16.0, 9.0, 40.0, 14.0, 7.0, 10.0, 10.0, 6.0, 10.0, 10.0, 7.0, 14.0, 14.0, 11.0, 24.0, 30.0, 24.0, 40.0, 40.0];
            for (c, w) in widths.iter().take(cols).enumerate() {
                ws.set_column_width(c as u16, *w).map_err(|e| e.to_string())?;
            }
            ws.set_freeze_panes(1, 1).map_err(|e| e.to_string())?;
            if n > 0 {
                ws.autofilter(0, 0, n as u32, (cols - 1) as u16).map_err(|e| e.to_string())?;
            }
            let bytes = wb.save_to_buffer().map_err(|e| e.to_string())?;
            Ok((bytes, n))
        }
        other => Err(format!("unknown table format '{other}' (use xlsx, csv or tsv)")),
    }
}

fn protein_db(g: &LoadedGenome) -> &crate::homology::ProteinDb {
    g.proteins.get_or_init(|| {
        let mut items = Vec::new();
        for f in g.genome.features.iter().filter(|f| f.kind == "CDS") {
            let rec = &g.genome.records[f.record as usize];
            let nt = if rec.sequence.is_empty() { Vec::new() } else { seq::extract(&rec.sequence, &f.location) };
            let (p, _, _) = feature_protein(f, &nt);
            if !p.is_empty() {
                items.push((f.id, p));
            }
        }
        crate::homology::ProteinDb::build(items)
    })
}

fn dna_codes(g: &LoadedGenome) -> &Vec<Vec<u8>> {
    g.dna_codes.get_or_init(|| g.genome.records.iter().map(|r| crate::homology::encode_dna(&r.sequence)).collect())
}

/// The feature that best covers a DNA hit (protein-coding and RNA genes first).
fn feature_at(g: &LoadedGenome, record: usize, start: u64, end: u64) -> Option<u32> {
    let ix = g.indexes.get(record)?;
    let mut best: Option<(u64, u8, u32)> = None;
    for fid in ix.query(start, end) {
        let f = &g.genome.features[fid as usize];
        let rank = match f.kind.as_str() {
            "CDS" | "rRNA" | "tRNA" | "ncRNA" | "tmRNA" => 2,
            "gene" => 1,
            "source" => continue,
            _ => 0,
        };
        let ov = end.min(f.location.max_end()).saturating_sub(start.max(f.location.min_start()));
        if ov == 0 {
            continue;
        }
        if best.map_or(true, |(o, r, _)| (rank, ov) > (r, o)) {
            best = Some((ov, rank, fid));
        }
    }
    best.map(|b| b.2)
}

/// BLAST-like search of genes (or pasted sequences) against the open genomes.
fn homology_search(source: Option<&LoadedGenome>, a: &HomologyArg, targets: &[Arc<LoadedGenome>]) -> Result<Value, String> {
    use crate::homology as h;
    let max_e = a.evalue.unwrap_or(1e-5).max(0.0);
    let max_hits = a.max_hits.unwrap_or(50).clamp(1, 1000);
    // queries: (label, description, letters, is protein, source feature)
    let mut queries: Vec<(String, String, String, bool, Option<(u32, u32)>)> = Vec::new();
    if let Some(g) = source {
        for &id in a.ids.iter().take(5000) {
            let Some(f) = g.genome.features.get(id as usize) else { continue };
            let rec = &g.genome.records[f.record as usize];
            let label = f.qualifier("locus_tag").map(str::to_string).unwrap_or_else(|| f.name.clone());
            let desc = f.qualifier("product").unwrap_or("").to_string();
            let nt = if rec.sequence.is_empty() { Vec::new() } else { seq::extract(&rec.sequence, &f.location) };
            if a.molecule == "protein" {
                let (p, _, _) = feature_protein(f, &nt);
                if !p.is_empty() {
                    queries.push((label, desc, p, true, Some((g.id, id))));
                }
            } else if !nt.is_empty() {
                queries.push((label, desc, String::from_utf8_lossy(&nt).into_owned(), false, Some((g.id, id))));
            }
        }
    }
    for (name, sq) in h::parse_fasta(&a.fasta).into_iter().take(5000) {
        let is_prot = match a.molecule.as_str() {
            "protein" => true,
            "dna" => false,
            _ => !h::looks_like_dna(&sq),
        };
        let mut parts = name.splitn(2, char::is_whitespace);
        let label = parts.next().unwrap_or("query").to_string();
        let desc = parts.next().unwrap_or("").to_string();
        queries.push((label, desc, sq, is_prot, None));
    }
    if queries.is_empty() {
        return Err(if a.molecule == "protein" { "nothing to search: no protein among the chosen genes (only CDS have one), and no sequence pasted".into() } else { "nothing to search: no DNA sequence".into() });
    }
    let need_prot = queries.iter().any(|q| q.3);
    let need_dna = queries.iter().any(|q| !q.3);
    let pdbs: Vec<&h::ProteinDb> = if need_prot { targets.iter().map(|g| protein_db(g)).collect() } else { Vec::new() };
    let ndbs: Vec<Vec<Vec<u8>>> = if need_dna { targets.iter().map(|g| dna_codes(g).clone()).collect() } else { Vec::new() };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).min(8);
    let chunk = queries.len().div_ceil(threads).max(1);
    let results: Vec<Vec<h::Hit>> = std::thread::scope(|sc| {
        let handles: Vec<_> = queries
            .chunks(chunk)
            .map(|qs| {
                let (pdbs, ndbs) = (&pdbs, &ndbs);
                sc.spawn(move || {
                    qs.iter()
                        .map(|q| {
                            if q.3 {
                                h::search_protein(&h::encode_protein(q.2.trim_end_matches('*').as_bytes()), pdbs, max_e, max_hits)
                            } else {
                                h::search_dna(&h::encode_dna(q.2.as_bytes()), ndbs, max_e, max_hits)
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles.into_iter().flat_map(|t| t.join().unwrap_or_default()).collect()
    });
    let mut out = Vec::new();
    for (q, hits) in queries.iter().zip(results) {
        let qlen = q.2.trim_end_matches('*').len();
        let mut rows = Vec::new();
        for hit in hits {
            let g = &targets[hit.db];
            let (fid, record, start, end, strand, slen) = if q.3 {
                let db = protein_db(g);
                let fid = db.ids[hit.target];
                let f = &g.genome.features[fid as usize];
                let st = if f.location.strand() == crate::model::Strand::Reverse { -1 } else { 1 };
                (Some(fid), f.record as usize, f.location.min_start(), f.location.max_end(), st, db.seqs[hit.target].len())
            } else {
                let (s0, s1) = (hit.aln.s_start as u64, hit.aln.s_end as u64);
                (feature_at(g, hit.target, s0, s1), hit.target, s0, s1, hit.strand as i32, g.genome.records[hit.target].sequence.len())
            };
            let f = fid.map(|i| &g.genome.features[i as usize]);
            let al = hit.aln.length.max(1);
            let same = q.4.is_some_and(|(sg, sf)| sg == g.id && Some(sf) == fid);
            rows.push(json!({
                "genomeId": g.id, "genome": g.genome.name, "record": record, "recordName": g.genome.records[record].name,
                "featureId": fid, "locusTag": f.and_then(|f| f.qualifier("locus_tag")).unwrap_or(""),
                "gene": f.and_then(|f| f.qualifier("gene")).unwrap_or(""), "product": f.and_then(|f| f.qualifier("product")).unwrap_or(""),
                "kind": f.map(|f| f.kind.as_str()).unwrap_or(""),
                "start": start, "end": end, "strand": strand, "self": same,
                "identity": 100.0 * hit.aln.identities as f64 / al as f64,
                "positives": 100.0 * hit.aln.positives as f64 / al as f64,
                "alnLen": hit.aln.length, "gaps": hit.aln.gaps,
                "qStart": hit.aln.q_start + 1, "qEnd": hit.aln.q_end,
                "sStart": hit.aln.s_start + 1, "sEnd": hit.aln.s_end, "subjectLen": slen,
                "qCov": 100.0 * (hit.aln.q_end - hit.aln.q_start) as f64 / qlen.max(1) as f64,
                "sCov": if q.3 { 100.0 * (hit.aln.s_end - hit.aln.s_start) as f64 / slen.max(1) as f64 } else { Value::Null.as_f64().unwrap_or(f64::NAN) },
                "evalue": hit.evalue, "bits": hit.bits, "score": hit.aln.score,
                "alignment": hit.aln.text(),
            }));
        }
        out.push(json!({
            "label": q.0, "description": q.1, "length": qlen, "molecule": if q.3 { "protein" } else { "dna" },
            "sourceGenome": q.4.map(|x| x.0), "sourceFeature": q.4.map(|x| x.1), "hits": rows,
        }));
    }
    Ok(json!({
        "queries": out,
        "searched": targets.iter().map(|g| json!({ "id": g.id, "name": g.genome.name, "proteins": if need_prot { protein_db(g).ids.len() } else { 0 } })).collect::<Vec<_>>(),
    }))
}

/// A plain table (numbers stay numbers) as an .xlsx workbook.
pub fn simple_xlsx(sheet: &str, headers: &[String], rows: &[Vec<Value>]) -> Result<Vec<u8>, String> {
    xlsx_workbook(&[(sheet.to_string(), headers.to_vec(), rows.to_vec())])
}

/// Workbook with one worksheet per (name, headers, rows).
pub fn xlsx_workbook(sheets: &[(String, Vec<String>, Vec<Vec<Value>>)]) -> Result<Vec<u8>, String> {
    let mut wb = rust_xlsxwriter::Workbook::new();
    let mut used: Vec<String> = Vec::new();
    for (sheet, headers, rows) in sheets {
        add_sheet(&mut wb, &mut used, sheet, headers, rows)?;
    }
    wb.save_to_buffer().map_err(|e| e.to_string())
}

fn add_sheet(wb: &mut rust_xlsxwriter::Workbook, used: &mut Vec<String>, sheet: &str, headers: &[String], rows: &[Vec<Value>]) -> Result<(), String> {
    use rust_xlsxwriter::Format;
    let ws = wb.add_worksheet();
    let name: String = sheet.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    // sheet names must be unique and not empty
    let mut name = if name.trim().is_empty() { "Sheet".to_string() } else { name };
    let mut k = 2;
    while used.contains(&name.to_lowercase()) {
        name = format!("{} {}", name.chars().take(27).collect::<String>(), k);
        k += 1;
    }
    used.push(name.to_lowercase());
    ws.set_name(&name).map_err(|e| e.to_string())?;
    let bold = Format::new().set_bold();
    let mut widths: Vec<usize> = headers.iter().map(|h| h.len()).collect();
    for (c, h) in headers.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, h, &bold).map_err(|e| e.to_string())?;
    }
    for (i, r) in rows.iter().enumerate() {
        for (c, v) in r.iter().enumerate().take(16_000) {
            let (row, col) = ((i + 1) as u32, c as u16);
            match v {
                Value::Number(n) => {
                    ws.write_number(row, col, n.as_f64().unwrap_or(0.0)).map_err(|e| e.to_string())?;
                }
                Value::Null => {}
                Value::String(t) => {
                    let t: String = t.chars().take(32_767).collect();
                    if let Some(w) = widths.get_mut(c) {
                        *w = (*w).max(t.chars().count().min(60));
                    }
                    ws.write_string(row, col, &t).map_err(|e| e.to_string())?;
                }
                other => {
                    ws.write_string(row, col, other.to_string()).map_err(|e| e.to_string())?;
                }
            }
        }
    }
    for (c, w) in widths.iter().enumerate() {
        ws.set_column_width(c as u16, (*w as f64 + 2.0).clamp(6.0, 62.0)).map_err(|e| e.to_string())?;
    }
    ws.set_freeze_panes(1, 0).map_err(|e| e.to_string())?;
    if !rows.is_empty() && !headers.is_empty() {
        ws.autofilter(0, 0, rows.len() as u32, (headers.len() - 1) as u16).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Standard base64 with padding.
pub fn encode_base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = [c[0], *c.get(1).unwrap_or(&0), *c.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

/// Standard base64 (with or without padding); None on invalid input.
fn decode_base64(s: &str) -> Option<Vec<u8>> {
    fn val(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    }
    let clean: Vec<u8> = s.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let mut acc = 0u32;
        for (i, &c) in chunk.iter().enumerate() {
            acc |= val(c)? << (18 - 6 * i as u32);
        }
        out.push((acc >> 16) as u8);
        if chunk.len() > 2 {
            out.push((acc >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(acc as u8);
        }
        if chunk.len() == 1 {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod b64_tests {
    #[test]
    fn decodes() {
        assert_eq!(super::decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(super::decode_base64("aGVsbG8gd29ybGQ").unwrap(), b"hello world");
        assert!(super::decode_base64("a$==").is_none());
    }
}

/// Today's date (UTC) as (year, month, day).
fn today() -> (u32, u32, u32) {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    // civil date from days since 1970-01-01 (H. Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y as u32, m as u32, d as u32)
}

// ---------- exports of whole sets ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportSetArg {
    genome_id: u32,
    /// genes | cds | proteins | intergenic | upstream | gff3
    what: String,
    /// bases before each gene (upstream), default 300
    #[serde(default)]
    length: Option<u64>,
    /// shortest intergenic region kept, default 1
    #[serde(default)]
    min_length: Option<u64>,
    #[serde(default)]
    path: Option<String>,
}

fn wrap(out: &mut String, seq: &[u8]) {
    for c in seq.chunks(60) {
        out.push_str(std::str::from_utf8(c).unwrap_or(""));
        out.push('\n');
    }
}

fn tag_of(f: &crate::model::Feature) -> String {
    f.qualifier("locus_tag").filter(|t| !t.is_empty()).map(str::to_string).unwrap_or_else(|| f.name.replace(' ', "_"))
}

fn export_set(g: &LoadedGenome, a: &ExportSetArg) -> Result<(String, usize), String> {
    use crate::model::Strand;
    let gn = &g.genome;
    let fasta = |ids: Vec<u32>, protein: bool| -> Result<(String, usize), String> {
        let v = features_fasta(g, &ids, protein, 60)?;
        Ok((v["fasta"].as_str().unwrap_or("").to_string(), v["count"].as_u64().unwrap_or(0) as usize))
    };
    let cds = || gn.features.iter().filter(|f| f.kind == "CDS").map(|f| f.id).collect::<Vec<u32>>();
    match a.what.as_str() {
        "genes" => fasta(g.count_model.features.clone(), false),
        "cds" => fasta(cds(), false),
        "proteins" => fasta(cds(), true),
        "gff3" => Ok((crate::edit::gff3(gn), gn.features.len())),
        "intergenic" | "upstream" => {
            if gn.records.iter().all(|r| r.sequence.is_empty()) {
                return Err("this file has no sequence".into());
            }
            let mut out = String::new();
            let mut n = 0;
            let mut by_rec: Vec<Vec<&crate::model::Feature>> = vec![Vec::new(); gn.records.len()];
            for &fid in &g.count_model.features {
                let f = &gn.features[fid as usize];
                by_rec[f.record as usize].push(f);
            }
            let sign = |f: &crate::model::Feature| if f.location.strand() == Strand::Reverse { '-' } else { '+' };
            for (ri, genes) in by_rec.iter_mut().enumerate() {
                let rec = &gn.records[ri];
                if rec.sequence.is_empty() {
                    continue;
                }
                let len = rec.sequence.len() as u64;
                genes.sort_by_key(|f| f.location.min_start());
                if a.what == "upstream" {
                    let l = a.length.unwrap_or(300).clamp(1, 5000);
                    for f in genes.iter() {
                        let rev = f.location.strand() == Strand::Reverse;
                        let (s, e) = if rev { (f.location.max_end().min(len), (f.location.max_end() + l).min(len)) } else { (f.location.min_start().saturating_sub(l), f.location.min_start().min(len)) };
                        if e <= s {
                            continue;
                        }
                        let sq = &rec.sequence[s as usize..e as usize];
                        let sq = if rev { seq::reverse_complement(sq) } else { sq.to_vec() };
                        out.push_str(&format!(">{}_upstream {} {} [{}:{}-{}({}), {} bp before the start, 5'->3' as the gene]\n", tag_of(f), f.qualifier("gene").unwrap_or(""), f.qualifier("product").unwrap_or(""), rec.name, s + 1, e, sign(f), e - s));
                        wrap(&mut out, &sq);
                        n += 1;
                    }
                } else {
                    let min = a.min_length.unwrap_or(1).max(1);
                    let mut end = 0u64;
                    let mut left: Option<&crate::model::Feature> = None;
                    let name = |f: Option<&crate::model::Feature>| f.map_or("start of the sequence".to_string(), |f| format!("{}({})", tag_of(f), sign(f)));
                    let mut emit = |s: u64, e: u64, l: Option<&crate::model::Feature>, r: Option<&crate::model::Feature>, out: &mut String| {
                        if e > s && e - s >= min {
                            out.push_str(&format!(">IGR_{}_{}_{} between {} and {} [{} bp]\n", rec.name, s + 1, e, name(l), r.map_or("end of the sequence".to_string(), |f| format!("{}({})", tag_of(f), sign(f))), e - s));
                            wrap(out, &rec.sequence[s as usize..e as usize]);
                            n += 1;
                        }
                    };
                    for f in genes.iter() {
                        emit(end, f.location.min_start().min(len), left, Some(f), &mut out);
                        if f.location.max_end() > end {
                            end = f.location.max_end().min(len);
                            left = Some(f);
                        }
                    }
                    emit(end, len, left, None, &mut out);
                }
            }
            Ok((out, n))
        }
        _ => Err("unknown export".into()),
    }
}

// ---------- genes against a database of the user, or against another genome ----------

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DbSearchArg {
    /// threads to use; none or 0 = every core but one
    #[serde(default)]
    threads: Option<usize>,
    genome_id: u32,
    /// features to search (empty = all CDS for proteins, all genes for DNA)
    #[serde(default)]
    ids: Vec<u32>,
    /// FASTA file of the database, or its text
    #[serde(default)]
    db_path: Option<String>,
    #[serde(default)]
    db_fasta: Option<String>,
    /// instead of a file: the proteins of another open genome
    #[serde(default)]
    target_genome: Option<u32>,
    /// also search backwards and mark reciprocal best hits (with target_genome)
    #[serde(default)]
    reciprocal: bool,
    #[serde(default)]
    evalue: Option<f64>,
    /// percent
    #[serde(default)]
    min_identity: Option<f64>,
    /// percent of the query covered by the alignment
    #[serde(default)]
    min_coverage: Option<f64>,
    #[serde(default)]
    max_hits: Option<usize>,
}

/// How many threads a long job uses: the number asked, or every core but one (left to the system).
fn thread_count(asked: Option<usize>) -> usize {
    let cores = std::thread::available_parallelism().map_or(2, |x| x.get());
    match asked {
        Some(n) if n > 0 => n.min(cores).min(256),
        _ => cores.saturating_sub(1).max(1),
    }
}

fn in_threads<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Mutex<Vec<Option<T>>> = Mutex::new((0..n).map(|_| None).collect());
    std::thread::scope(|sc| {
        for _ in 0..threads {
            sc.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::SeqCst);
                if k >= n {
                    break;
                }
                let v = f(k);
                out.lock().unwrap()[k] = Some(v);
            });
        }
    });
    out.into_inner().unwrap().into_iter().map(|x| x.unwrap()).collect()
}

/// counts one finished gene when it goes out of scope
struct Counted<'a>(&'a std::sync::atomic::AtomicUsize);
impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

fn db_search(g: &LoadedGenome, a: &DbSearchArg, other: Option<&LoadedGenome>, progress: &SearchProgress) -> Result<Value, String> {
    use crate::homology as h;
    let max_e = a.evalue.unwrap_or(1e-30).max(0.0);
    let (min_id, min_cov) = (a.min_identity.unwrap_or(0.0), a.min_coverage.unwrap_or(0.0));
    let max_hits = a.max_hits.unwrap_or(5).clamp(1, 50);
    // the database: names, descriptions, and either proteins or DNA
    let mut names: Vec<(String, String)> = Vec::new();
    let own: h::ProteinDb;
    let mut dna: Vec<Vec<u8>> = Vec::new();
    let (pdb, db_name): (Option<&h::ProteinDb>, String) = if let Some(o) = other {
        let db = protein_db(o);
        names = db.ids.iter().map(|&i| { let f = &o.genome.features[i as usize]; (tag_of(f), f.qualifier("product").unwrap_or("").to_string()) }).collect();
        (Some(db), o.genome.name.clone())
    } else {
        let text = match (&a.db_path, &a.db_fasta) {
            (Some(p), _) if !p.is_empty() => {
                let mut bytes = std::fs::read(p).map_err(|e| format!("cannot read '{}': {}", p, e))?;
                if bytes.starts_with(&[0x1f, 0x8b]) {
                    use std::io::Read;
                    let mut out = Vec::new();
                    flate2::read::MultiGzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e| format!("cannot decompress '{}': {}", p, e))?;
                    bytes = out;
                }
                String::from_utf8_lossy(&bytes).into_owned()
            }
            (_, Some(t)) => t.clone(),
            _ => return Err("choose a FASTA file to search".into()),
        };
        let entries = h::parse_fasta(&text);
        if entries.is_empty() {
            return Err("no sequence found: the database must be a FASTA file".into());
        }
        let is_dna = entries.iter().take(50).all(|e| h::looks_like_dna(&e.1));
        let mut items = Vec::new();
        for (name, sq) in entries {
            let mut parts = name.splitn(2, char::is_whitespace);
            let id = parts.next().unwrap_or("").to_string();
            let desc = parts.next().unwrap_or("").trim().to_string();
            // (ProteinDb drops proteins shorter than 5: keep the names aligned with what it keeps)
            if is_dna {
                dna.push(h::encode_dna(sq.as_bytes()));
                names.push((id, desc));
            } else if sq.trim_end_matches('*').len() >= 5 {
                items.push((names.len() as u32, sq));
                names.push((id, desc));
            }
        }
        let label = a.db_path.as_deref().and_then(|p| p.rsplit(['/', '\\']).next()).unwrap_or("pasted sequences").to_string();
        if is_dna {
            (None, label)
        } else {
            own = h::ProteinDb::build(items);
            (Some(&own), label)
        }
    };
    let protein = pdb.is_some();
    if protein && pdb.unwrap().ids.is_empty() || !protein && dna.is_empty() {
        return Err("the database has no usable sequence".into());
    }
    let ids: Vec<u32> = if a.ids.is_empty() {
        if protein { g.genome.features.iter().filter(|f| f.kind == "CDS").map(|f| f.id).collect() } else { g.count_model.features.clone() }
    } else {
        a.ids.iter().copied().filter(|&i| (i as usize) < g.genome.features.len()).collect()
    };
    let query = |fid: u32| -> String {
        let f = &g.genome.features[fid as usize];
        let rec = &g.genome.records[f.record as usize];
        let nt = if rec.sequence.is_empty() { Vec::new() } else { seq::extract(&rec.sequence, &f.location) };
        if protein { feature_protein(f, &nt).0.trim_end_matches('*').to_string() } else { String::from_utf8_lossy(&nt).into_owned() }
    };
    let dbs_dna = [dna];
    let slen = |t: usize| if protein { pdb.unwrap().seqs[t].len() } else { dbs_dna[0][t].len() };
    let threads = thread_count(a.threads);
    progress.total.store(ids.len(), Ordering::SeqCst);
    let found: Vec<(usize, Vec<h::Hit>)> = in_threads(ids.len(), threads, |k| {
        if progress.stop.load(Ordering::SeqCst) {
            return (k, Vec::new());
        }
        let _count = Counted(&progress.done);
        let q = query(ids[k]);
        if q.is_empty() {
            return (0, Vec::new());
        }
        // ask for more than is shown: identity and coverage are applied afterwards
        let hits = if protein { h::search_protein(&h::encode_protein(q.as_bytes()), &[pdb.unwrap()], max_e, max_hits * 4) } else { h::search_dna(&h::encode_dna(q.as_bytes()), &dbs_dna, max_e, max_hits * 4) };
        (q.len(), hits)
    });
    // reciprocal best hits: the best hit of each database protein among the proteins of this genome
    let back: Option<Vec<Option<u32>>> = match (other, a.reciprocal, pdb) {
        (Some(o), true, Some(db)) => {
            let mine = protein_db(g);
            let _ = o;
            Some(in_threads(db.seqs.len(), threads, |t| h::search_protein(&db.seqs[t], &[mine], max_e, 1).first().map(|x| mine.ids[x.target])))
        }
        _ => None,
    };
    let mut rows = Vec::new();
    let (mut with_hit, mut queried) = (0usize, 0usize);
    for (k, (qlen, hits)) in found.into_iter().enumerate() {
        let f = &g.genome.features[ids[k] as usize];
        if qlen == 0 {
            continue;
        }
        queried += 1;
        let mut list = Vec::new();
        for x in hits {
            let al = x.aln.length.max(1) as f64;
            let ident = 100.0 * x.aln.identities as f64 / al;
            let qcov = 100.0 * (x.aln.q_end - x.aln.q_start) as f64 / qlen as f64;
            if ident < min_id || qcov < min_cov || list.len() >= max_hits {
                continue;
            }
            let t = if protein { pdb.unwrap().ids[x.target] as usize } else { x.target };
            let (name, desc) = if other.is_some() { names[x.target].clone() } else { names[t].clone() };
            let sl = slen(x.target);
            list.push(json!({
                "hit": name, "description": desc, "identity": ident, "alnLen": x.aln.length,
                "mismatches": x.aln.length - x.aln.identities - x.aln.gaps, "gaps": x.aln.gaps,
                "qStart": x.aln.q_start + 1, "qEnd": x.aln.q_end, "sStart": x.aln.s_start + 1, "sEnd": x.aln.s_end,
                "qCov": qcov, "sCov": 100.0 * (x.aln.s_end - x.aln.s_start) as f64 / sl.max(1) as f64, "subjectLen": sl,
                "evalue": x.evalue, "bits": x.bits, "strand": x.strand,
                "reciprocal": back.as_ref().map(|b| b[x.target] == Some(f.id)),
                "hitFeature": other.map(|_| pdb.unwrap().ids[x.target]),
            }));
        }
        with_hit += !list.is_empty() as usize;
        rows.push(json!({
            "id": f.id, "label": tag_of(f), "gene": f.qualifier("gene").unwrap_or(""), "product": f.qualifier("product").unwrap_or(""),
            "length": qlen, "hits": list,
        }));
    }
    Ok(json!({
        "rows": rows, "queried": queried, "withHit": with_hit, "molecule": if protein { "protein" } else { "dna" },
        "database": { "name": db_name, "sequences": names.len(), "letters": if protein { pdb.unwrap().total } else { dbs_dna[0].iter().map(|x| x.len() as u64).sum() } },
        "settings": { "evalue": max_e, "minIdentity": min_id, "minCoverage": min_cov },
    }))
}

/// General features of a genome, for the overview and its report.
fn genome_summary(g: &LoadedGenome) -> Value {
    let gn = &g.genome;
    let total: u64 = gn.records.iter().map(|r| r.length).sum();
    let (mut gc, mut acgt) = (0u64, 0u64);
    let mut records = Vec::new();
    let mut coding = 0u64;
    for (ri, r) in gn.records.iter().enumerate() {
        let (mut c, mut n) = (0u64, 0u64);
        for &b in &r.sequence {
            match b {
                b'G' | b'C' => {
                    c += 1;
                    n += 1;
                }
                b'A' | b'T' => n += 1,
                _ => {}
            }
        }
        gc += c;
        acgt += n;
        // bases covered by at least one gene
        let mut spans: Vec<(u64, u64)> = g.count_model.features.iter().enumerate().filter(|(_, &f)| gn.features[f as usize].record as usize == ri).flat_map(|(i, _)| g.count_model.spans[i].iter().copied()).collect();
        spans.sort_unstable();
        let (mut cov, mut end) = (0u64, 0u64);
        for (a, b) in spans {
            cov += b.saturating_sub(a.max(end));
            end = end.max(b);
        }
        coding += cov;
        let genes = g.count_model.features.iter().filter(|&&f| gn.features[f as usize].record as usize == ri).count();
        records.push(json!({ "name": r.name, "description": r.definition, "length": r.length, "circular": r.circular,
            "gc": if n > 0 { Some(100.0 * c as f64 / n as f64) } else { None }, "genes": genes, "coding": if r.length > 0 { 100.0 * cov as f64 / r.length as f64 } else { 0.0 } }));
    }
    let mut lens: Vec<u64> = gn.records.iter().map(|r| r.length).collect();
    lens.sort_unstable_by(|a, b| b.cmp(a));
    let mut acc = 0;
    let n50 = lens.iter().find(|&&l| { acc += l; acc * 2 >= total }).copied().unwrap_or(0);
    let count = |k: &str| gn.features.iter().filter(|f| f.kind == k).count();
    let cds: Vec<&crate::model::Feature> = gn.features.iter().filter(|f| f.kind == "CDS").collect();
    let cds_len: Vec<u64> = cds.iter().map(|f| f.location.spliced_len()).collect();
    let mut sorted = cds_len.clone();
    sorted.sort_unstable();
    let named = |pat: &[&str]| cds.iter().filter(|f| { let p = f.qualifier("product").unwrap_or("").to_lowercase(); pat.iter().any(|x| p.contains(x)) }).count();
    let mut kinds: Vec<(String, usize)> = {
        let mut m: HashMap<&str, usize> = HashMap::new();
        for f in &gn.features {
            *m.entry(f.kind.as_str()).or_default() += 1;
        }
        m.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
    };
    kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let has_seq = acgt > 0;
    let usage = if has_seq && !cds.is_empty() { Some(crate::codons::codon_usage(gn, &g.count_model, 11)) } else { None };
    json!({
        "name": gn.name, "format": gn.format, "totalLength": total, "records": records, "n50": n50, "largest": lens.first().copied().unwrap_or(0),
        "gc": if has_seq { Some(100.0 * gc as f64 / acgt as f64) } else { None },
        "genes": g.count_model.features.len(), "cds": cds.len(), "rrna": count("rRNA"), "trna": count("tRNA"), "tmrna": count("tmRNA"),
        "ncrna": count("ncRNA") + count("misc_RNA"), "pseudo": gn.features.iter().filter(|f| f.is_pseudo() && (f.kind == "CDS" || (f.kind == "gene" && !f.has_child))).count(),
        "coding": if total > 0 { 100.0 * coding as f64 / total as f64 } else { 0.0 },
        "genesPerKb": if total > 0 { 1000.0 * g.count_model.features.len() as f64 / total as f64 } else { 0.0 },
        "cdsMean": if cds_len.is_empty() { 0.0 } else { cds_len.iter().sum::<u64>() as f64 / cds_len.len() as f64 },
        "cdsMedian": sorted.get(sorted.len() / 2).copied().unwrap_or(0), "cdsShortest": sorted.first().copied().unwrap_or(0), "cdsLongest": sorted.last().copied().unwrap_or(0),
        "hypothetical": named(&["hypothetical", "uncharacterized", "unknown function", "duf"]),
        "plusStrand": g.count_model.features.iter().filter(|&&f| gn.features[f as usize].location.strand() != crate::model::Strand::Reverse).count(),
        "kinds": kinds,
        "codons": usage.as_ref().map(|u| json!({ "gc3": u.mean_gc3, "cai": u.mean_cai, "enc": u.mean_enc, "reference": u.reference_set, "table": u.table,
            "starts": start_codons(gn, &cds), "stops": stop_codons(gn, &cds) })),
    })
}

fn edge_codons(gn: &crate::model::Genome, cds: &[&crate::model::Feature], last: bool) -> Vec<(String, usize)> {
    let mut m: HashMap<String, usize> = HashMap::new();
    for f in cds.iter().filter(|f| !f.is_pseudo() && !(if last { f.location.partial3 } else { f.location.partial5 })) {
        let s = seq::extract(&gn.records[f.record as usize].sequence, &f.location);
        if s.len() >= 6 && s.len() % 3 == 0 {
            let c = if last { &s[s.len() - 3..] } else { &s[..3] };
            *m.entry(String::from_utf8_lossy(c).into_owned()).or_default() += 1;
        }
    }
    let mut v: Vec<(String, usize)> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(6);
    v
}
fn start_codons(gn: &crate::model::Genome, cds: &[&crate::model::Feature]) -> Vec<(String, usize)> {
    edge_codons(gn, cds, false)
}
fn stop_codons(gn: &crate::model::Genome, cds: &[&crate::model::Feature]) -> Vec<(String, usize)> {
    edge_codons(gn, cds, true)
}
