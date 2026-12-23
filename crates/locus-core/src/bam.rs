//! BAM support: per-strand coverage, reads for display, and per-gene counts.
//!
//! When a BAM is added it is scanned once in the background. The scan
//! builds a coverage summary (bins of `BIN` bp per strand), counts fragments
//! per gene for the three library types at once (unstranded, forward,
//! reverse) and collects quality figures, so switching the library type or
//! the normalisation is instant. Zoomed-in views query the BAM through its
//! index (.bai or .csi).
//!
//! Counting follows featureCounts defaults: a fragment is assigned to a gene
//! when its aligned blocks overlap exactly one gene by at least one base;
//! fragments overlapping several genes are ambiguous; multi-mapping reads
//! (NH > 1), secondary, supplementary, QC-failed and unmapped reads are
//! skipped; duplicates are counted, as in featureCounts.
//! Paired reads are counted once per fragment, with the blocks of both mates.

use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use noodles::bam;
use noodles::core::{Position, Region};
use noodles::sam;
use noodles::sam::alignment::record::cigar::op::Kind;
use noodles::sam::alignment::record::data::field::Tag;
use serde::Serialize;

use crate::index::IntervalIndex;
use crate::model::{Genome, Record, Strand};

/// Size of a coverage summary bin, in bp.
pub const BIN: u64 = 32;

/// Feature kinds that receive counts. Genes are counted only when no CDS/RNA
/// child represents them.
pub const COUNTED_KINDS: &[&str] = &["CDS", "rRNA", "tRNA", "ncRNA", "tmRNA", "misc_RNA", "RNase_P_RNA", "SRP_RNA", "antisense_RNA"];

/// Countable features of a genome and their index, built once per genome.
///
/// Some annotations describe two products of one gene as two features with
/// the same locus_tag (in E. coli K-12: infB, clpB, dnaX, cheA, mrcB, mcrB,
/// each with a long and a short protein from two start codons). They are one
/// gene for counting, as in featureCounts, where rows with the same gene
/// identifier are merged: otherwise every read of such a gene would overlap
/// "two genes", be ambiguous, and the gene would get no counts at all.
pub struct CountModel {
    /// feature ids (into Genome::features), in genome order: one per gene
    pub features: Vec<u32>,
    /// per record: index over countable features; values are positions in `features`
    pub index: Vec<IntervalIndex>,
    /// per gene: the parts that receive reads (0-based half-open), all its features together
    pub spans: Vec<Vec<(u64, u64)>>,
    /// per gene: the other features merged into it (feature ids)
    pub also: Vec<Vec<u32>>,
    /// per gene: bases covered by its parts, for RPKM and TPM
    pub length: Vec<u64>,
}

impl CountModel {
    pub fn build(g: &Genome) -> Self {
        let mut features: Vec<u32> = Vec::new();
        let mut spans: Vec<Vec<(u64, u64)>> = Vec::new();
        let mut also: Vec<Vec<u32>> = Vec::new();
        // (record, strand, locus_tag) -> position in `features`
        let mut by_tag: HashMap<(u32, i8, &str), usize> = HashMap::new();
        for f in &g.features {
            let k = f.kind.as_str();
            if !(COUNTED_KINDS.contains(&k) || (k == "gene" && !f.has_child)) {
                continue;
            }
            let parts = f.location.spans.iter().map(|s| (s.start, s.end));
            let tag = f.qualifier("locus_tag").filter(|t| !t.is_empty());
            if let Some(&i) = tag.and_then(|t| by_tag.get(&(f.record, f.location.strand().as_i8(), t))) {
                spans[i].extend(parts);
                // the longest feature represents the gene
                let longer = f.location.max_end() - f.location.min_start() > {
                    let r = &g.features[features[i] as usize].location;
                    r.max_end() - r.min_start()
                };
                if longer {
                    also[i].push(features[i]);
                    features[i] = f.id;
                } else {
                    also[i].push(f.id);
                }
                continue;
            }
            if let Some(t) = tag {
                by_tag.insert((f.record, f.location.strand().as_i8(), t), features.len());
            }
            features.push(f.id);
            spans.push(parts.collect());
            also.push(Vec::new());
        }
        let mut items: Vec<Vec<(u64, u64, u32)>> = vec![Vec::new(); g.records.len()];
        let mut length = Vec::with_capacity(features.len());
        for (i, &fid) in features.iter().enumerate() {
            let rec = g.features[fid as usize].record as usize;
            let mut v = spans[i].clone();
            v.sort_unstable();
            let (mut total, mut end) = (0u64, 0u64);
            for &(a, b) in &v {
                items[rec].push((a, b, i as u32));
                total += b.saturating_sub(a.max(end));
                end = end.max(b);
            }
            length.push(total);
        }
        let index = items.into_iter().map(IntervalIndex::build).collect();
        CountModel { features, index, spans, also, length }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Library {
    Unstranded,
    Forward,
    Reverse,
}

impl Library {
    pub fn parse(s: &str) -> Option<Library> {
        match s {
            "unstranded" => Some(Library::Unstranded),
            "forward" => Some(Library::Forward),
            "reverse" => Some(Library::Reverse),
            _ => None,
        }
    }
    fn index(self) -> usize {
        match self {
            Library::Unstranded => 0,
            Library::Forward => 1,
            Library::Reverse => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanSettings {
    pub min_mapq: u8,
    pub count_multimapping: bool,
}

impl Default for ScanSettings {
    fn default() -> Self {
        ScanSettings { min_mapq: 0, count_multimapping: false }
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignStats {
    pub assigned: u64,
    pub no_feature: u64,
    pub ambiguous: u64,
}

/// Result of the background scan of one BAM.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub records_read: u64,
    pub unmapped: u64,
    pub secondary_or_supplementary: u64,
    pub multimapping: u64,
    pub low_mapq: u64,
    pub on_unknown_sequence: u64,
    /// fragments (reads, or read pairs) that passed the filters
    pub fragments: u64,
    pub paired: bool,
    /// per library type: unstranded, forward, reverse
    pub stats: [AssignStats; 3],
    /// fraction of unambiguous (unstranded) fragments on the gene's strand
    pub sense_fraction: f64,
    pub inferred_library: Library,
    /// assigned fragments (in the inferred library) by feature kind
    pub by_kind: Vec<(String, u64)>,
    #[serde(skip)]
    pub counts: [Vec<u32>; 3],
    /// coverage bins per genome record: (fragment-forward, fragment-reverse),
    /// summed aligned bases per BIN
    #[serde(skip)]
    pub coverage: Vec<(Vec<u32>, Vec<u32>)>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleInfo {
    pub id: u32,
    pub genome_id: u32,
    pub name: String,
    pub path: String,
    pub matched_records: usize,
    pub unmatched_references: Vec<String>,
    pub reference_audit: Vec<ReferenceAudit>,
    pub status: String,
    pub progress: f64,
    pub error: Option<String>,
    pub settings: ScanSettings,
    pub result: Option<ScanResult>,
}

pub struct Sample {
    pub id: u32,
    pub genome_id: u32,
    pub name: String,
    pub path: String,
    header: sam::Header,
    index: bam::Index,
    /// genome record -> BAM reference id
    pub record_to_ref: Vec<Option<usize>>,
    /// BAM reference id -> genome record
    pub ref_to_record: Vec<Option<usize>>,
    pub unmatched: Vec<String>,
    reference_audit: Vec<ReferenceAudit>,
    pub settings: Mutex<ScanSettings>,
    progress: AtomicU32, // per mille
    cancel: AtomicBool,
    /// number of the latest scan started: an older scan still running is stopped and its result discarded
    generation: AtomicU32,
    pub state: Mutex<ScanState>,
}

pub enum ScanState {
    Running,
    Done(Arc<ScanResult>),
    Failed(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReferenceAudit {
    pub reference: String,
    pub length: u64,
    pub contig: Option<String>,
    pub contig_length: Option<u64>,
    pub status: &'static str,
}

fn version_base(name: &str) -> Option<&str> {
    let (base, suffix) = name.rsplit_once('.')?;
    (!base.is_empty() && !suffix.is_empty() && suffix.bytes().all(|c| c.is_ascii_digit()))
        .then_some(base)
}

fn match_references(
    records: &[Record],
    refs: &[(String, u64)],
) -> (Vec<Option<usize>>, Vec<ReferenceAudit>) {
    let mut exact: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut versionless: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, record) in records.iter().enumerate() {
        for alias in [&record.name, &record.accession, &record.version]
            .into_iter()
            .map(String::as_str)
            .filter(|alias| !alias.is_empty())
        {
            let at = exact.entry(alias).or_default();
            if at.last() != Some(&i) {
                at.push(i);
            }
            if let Some(base) = version_base(alias) {
                let at = versionless.entry(base).or_default();
                if at.last() != Some(&i) {
                    at.push(i);
                }
            }
        }
    }

    let mut hits = vec![None; refs.len()];
    let mut audit = Vec::with_capacity(refs.len());
    let mut count = vec![0; records.len()];
    for (ri, (reference, length)) in refs.iter().enumerate() {
        let name = reference.as_str();
        let same = exact.get(name).map(Vec::as_slice).unwrap_or_default();
        let aliases = versionless.get(name).map(Vec::as_slice).unwrap_or_default();
        let mut row = ReferenceAudit {
            reference: reference.clone(),
            length: *length,
            contig: None,
            contig_length: None,
            status: "unmatched",
        };
        // A bare accession must be unique across both explicit and versioned aliases.
        let candidate = match (same, aliases) {
            ([one], []) => Some((*one, "exact")),
            ([one], [two]) if one == two => Some((*one, "exact")),
            ([], [one]) => Some((*one, "unversioned")),
            ([], []) => None,
            _ => { row.status = "ambiguous"; None }
        };
        if let Some((i, status)) = candidate {
            let record = &records[i];
            row.contig = Some(record.name.clone());
            row.contig_length = Some(record.length);
            if *length == record.length {
                row.status = status;
                hits[ri] = Some(i);
                count[i] += 1;
            } else {
                row.status = "length_mismatch";
            }
        }
        audit.push(row);
    }
    for (hit, row) in hits.iter_mut().zip(&mut audit) {
        if hit.is_some_and(|i| count[i] > 1) {
            *hit = None;
            row.status = "duplicate_mapping";
        }
    }
    (hits, audit)
}

impl Sample {
    pub fn open(id: u32, genome_id: u32, path: &str, g: &Genome) -> Result<Sample, String> {
        let mut reader = File::open(path)
            .map(bam::io::Reader::new)
            .map_err(|e| format!("cannot open '{}': {}", path, e))?;
        let header = reader
            .read_header()
            .map_err(|e| format!("'{}' does not look like a valid BAM file: {}", path, e))?;
        let index = bam::fs::read_associated_index(path).map_err(|_| {
            format!(
                "the index of '{}' is missing: create the .bai file with `samtools index` and try again",
                path
            )
        })?;
        let refs: Vec<_> = header.reference_sequences().iter().map(|(name, rs)| {
            (String::from_utf8_lossy(name).into_owned(), rs.length().get() as u64)
        }).collect();
        let (ref_to_record, reference_audit) = match_references(&g.records, &refs);
        let mut record_to_ref = vec![None; g.records.len()];
        let mut unmatched = Vec::new();
        for (ri, (hit, row)) in ref_to_record.iter().zip(&reference_audit).enumerate() {
            if let Some(gi) = *hit {
                record_to_ref[gi] = Some(ri);
            } else {
                unmatched.push(row.reference.clone());
            }
        }
        if record_to_ref.iter().all(Option::is_none) {
            let examples = reference_audit.iter().take(3)
                .map(|r| format!("{}: {}", r.reference, r.status.replace('_', " ")))
                .collect::<Vec<_>>().join(", ");
            return Err(format!("no BAM reference matches the assembly by name/accession and length ({})", examples));
        }
        let name = std::path::Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().trim_end_matches(".bam").to_string())
            .unwrap_or_else(|| path.to_string());
        Ok(Sample {
            id,
            genome_id,
            name,
            path: path.to_string(),
            header,
            index,
            record_to_ref,
            ref_to_record,
            unmatched,
            reference_audit,
            settings: Mutex::new(ScanSettings::default()),
            progress: AtomicU32::new(0),
            cancel: AtomicBool::new(false),
            generation: AtomicU32::new(0),
            state: Mutex::new(ScanState::Running),
        })
    }

    pub fn info(&self) -> SampleInfo {
        let (status, result, error) = match &*self.state.lock().unwrap() {
            ScanState::Running => ("running", None, None),
            ScanState::Done(r) => ("done", Some((**r).clone()), None),
            ScanState::Failed(e) => ("failed", None, Some(e.clone())),
        };
        SampleInfo {
            id: self.id,
            genome_id: self.genome_id,
            name: self.name.clone(),
            path: self.path.clone(),
            matched_records: self.record_to_ref.iter().filter(|r| r.is_some()).count(),
            unmatched_references: self.unmatched.clone(),
            reference_audit: self.reference_audit.clone(),
            status: status.into(),
            progress: self.progress.load(Ordering::Relaxed) as f64 / 1000.0,
            error,
            settings: *self.settings.lock().unwrap(),
            result,
        }
    }

    pub fn result(&self) -> Option<Arc<ScanResult>> {
        match &*self.state.lock().unwrap() {
            ScanState::Done(r) => Some(r.clone()),
            _ => None,
        }
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    fn reader(&self) -> io::Result<bam::io::Reader<noodles::bgzf::io::Reader<File>>> {
        File::open(&self.path).map(bam::io::Reader::new)
    }

    fn region(&self, record: usize, start: u64, end: u64) -> Option<Region> {
        let ri = (*self.record_to_ref.get(record)?)?;
        let (name, _) = self.header.reference_sequences().get_index(ri)?;
        let a = Position::try_from((start + 1) as usize).ok()?;
        let b = Position::try_from(end.max(start + 1) as usize).ok()?;
        Some(Region::new(name.clone(), a..=b))
    }
}

/// Aligned blocks of a record on the reference (0-based half-open), plus
/// deletions and insertions for display.
struct Aligned {
    start: u64,
    blocks: Vec<(u64, u64)>,
    deletions: Vec<(u64, u64)>,
    insertions: Vec<u64>,
    /// (reference position, read offset) of the start of every M/=/X block
    block_read_offsets: Vec<usize>,
}

fn aligned(rec: &bam::Record) -> io::Result<Option<Aligned>> {
    let start = match rec.alignment_start() {
        Some(p) => p?.get() as u64 - 1,
        None => return Ok(None),
    };
    let mut pos = start;
    let mut read_off = 0usize;
    let mut blocks = Vec::new();
    let mut deletions = Vec::new();
    let mut insertions = Vec::new();
    let mut offs = Vec::new();
    for op in rec.cigar().iter() {
        let op = op?;
        let n = op.len() as u64;
        match op.kind() {
            Kind::Match | Kind::SequenceMatch | Kind::SequenceMismatch => {
                // merge with a directly adjacent block (e.g. 10=1X10=)
                match blocks.last_mut() {
                    Some((_, e)) if *e == pos => *e += n,
                    _ => {
                        blocks.push((pos, pos + n));
                        offs.push(read_off);
                    }
                }
                pos += n;
                read_off += n as usize;
            }
            Kind::Deletion => {
                deletions.push((pos, pos + n));
                pos += n;
            }
            Kind::Skip => pos += n,
            Kind::Insertion => {
                insertions.push(pos);
                read_off += n as usize;
            }
            Kind::SoftClip => read_off += n as usize,
            Kind::HardClip | Kind::Pad => {}
        }
    }
    // deletions are part of the aligned extent for counting (as in featureCounts)
    Ok(Some(Aligned { start, blocks, deletions, insertions, block_read_offsets: offs }))
}

fn nh(rec: &bam::Record) -> i64 {
    rec.data()
        .get(&Tag::ALIGNMENT_HIT_COUNT)
        .and_then(|v| v.ok())
        .and_then(|v| v.as_int())
        .unwrap_or(1)
}

/// Strand of the fragment = strand of read 1 (read 2 is flipped).
fn fragment_strand(flags: sam::alignment::record::Flags) -> Strand {
    let rev = flags.is_reverse_complemented();
    let rev = if flags.is_segmented() && flags.is_last_segment() { !rev } else { rev };
    if rev {
        Strand::Reverse
    } else {
        Strand::Forward
    }
}

/// Counts the compressed bytes read, for the progress bar.
struct CountingReader<R> {
    inner: R,
    read: Arc<std::sync::atomic::AtomicU64>,
}

impl<R: io::Read> io::Read for CountingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.read.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

struct Pending {
    record: usize,
    blocks: Vec<(u64, u64)>,
    strand: Strand,
}


/// Scan a BAM: coverage summary, counts, quality figures.
pub fn scan(sample: &Sample, g: &Genome, model: &CountModel) -> Result<ScanResult, String> {
    let settings = *sample.settings.lock().unwrap();
    let generation = sample.generation.load(Ordering::SeqCst);
    let bytes_read = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let file = File::open(&sample.path).map_err(|e| e.to_string())?;
    let mut reader = bam::io::Reader::new(io::BufReader::with_capacity(
        1 << 20,
        CountingReader { inner: file, read: bytes_read.clone() },
    ));
    reader.read_header().map_err(|e| e.to_string())?;
    let file_len = std::fs::metadata(&sample.path).map(|m| m.len()).unwrap_or(1).max(1);
    let nf = model.features.len();
    let mut res = ScanResult {
        records_read: 0,
        unmapped: 0,
        secondary_or_supplementary: 0,
        multimapping: 0,
        low_mapq: 0,
        on_unknown_sequence: 0,
        fragments: 0,
        paired: false,
        stats: Default::default(),
        sense_fraction: 0.5,
        inferred_library: Library::Unstranded,
        by_kind: Vec::new(),
        counts: [vec![0; nf], vec![0; nf], vec![0; nf]],
        coverage: g
            .records
            .iter()
            .map(|r| {
                let n = (r.length.div_ceil(BIN)) as usize;
                (vec![0u32; n], vec![0u32; n])
            })
            .collect(),
    };
    let mut sense = 0u64;
    let mut antisense = 0u64;
    let mut pending: HashMap<Vec<u8>, Pending> = HashMap::new();
    let mut cand: Vec<(u32, [u8; 3])> = Vec::new(); // (feature, votes per library type)
    let mut mate_hits: Vec<u32> = Vec::new();

    let feature_strand: Vec<Strand> = model
        .features
        .iter()
        .map(|&fid| g.features[fid as usize].location.strand())
        .collect();

    // `mates`: aligned blocks of each read of the fragment (one for single-end), each with the
    // strand it gives to the fragment. In a proper pair the two agree; when both reads lie on the
    // same strand they do not, and featureCounts judges each read by its own strand: so does GBX.
    let mut assign = |record: usize, mates: &[(&[(u64, u64)], Strand)], res: &mut ScanResult| {
        let strand = mates[0].1;
        res.fragments += 1;
        // coverage
        let (fw, rv) = &mut res.coverage[record];
        let bins = if strand == Strand::Reverse { rv } else { fw };
        for &(s, e) in mates.iter().flat_map(|m| m.0.iter()) {
            let mut p = s;
            while p < e {
                let b = (p / BIN) as usize;
                let be = ((b as u64 + 1) * BIN).min(e);
                if let Some(x) = bins.get_mut(b) {
                    *x = x.saturating_add((be - p) as u32);
                }
                p = be;
            }
        }
        // candidate features with one vote per read that overlaps them
        // (featureCounts: the most-voted feature wins, ties are ambiguous)
        cand.clear();
        for &(blocks, mate_strand) in mates {
            let lo = blocks.iter().map(|b| b.0).min().unwrap_or(0);
            let hi = blocks.iter().map(|b| b.1).max().unwrap_or(0);
            mate_hits.clear();
            for i in model.index[record].query(lo, hi) {
                let hit = model.spans[i as usize].iter().any(|sp| blocks.iter().any(|&(s, e)| s < sp.1 && e > sp.0));
                if hit {
                    mate_hits.push(i);
                }
            }
            for &i in &mate_hits {
                let fs = feature_strand[i as usize];
                // unstranded, forward, reverse: is the gene on the strand this read asks for?
                let ok = [true, fs == mate_strand || fs == Strand::Unknown, fs != mate_strand || fs == Strand::Unknown];
                let k = match cand.iter().position(|c| c.0 == i) {
                    Some(k) => k,
                    None => {
                        cand.push((i, [0; 3]));
                        cand.len() - 1
                    }
                };
                for l in 0..3 {
                    cand[k].1[l] += ok[l] as u8;
                }
            }
        }
        for lib in [Library::Unstranded, Library::Forward, Library::Reverse] {
            let l = lib.index();
            let top = cand.iter().map(|c| c.1[l]).max().unwrap_or(0);
            let mut n = 0;
            let mut only = 0u32;
            for c in cand.iter().filter(|c| top > 0 && c.1[l] == top) {
                n += 1;
                only = c.0;
            }
            let st = &mut res.stats[lib.index()];
            match n {
                0 => st.no_feature += 1,
                1 => {
                    st.assigned += 1;
                    res.counts[lib.index()][only as usize] += 1;
                    if lib == Library::Unstranded {
                        let fs = feature_strand[only as usize];
                        if fs == strand {
                            sense += 1;
                        } else if fs != Strand::Unknown {
                            antisense += 1;
                        }
                    }
                }
                _ => st.ambiguous += 1,
            }
        }
    };

    let mut n: u64 = 0;
    for result in reader.records() {
        let rec = result.map_err(|e| format!("error reading the BAM: {}", e))?;
        n += 1;
        res.records_read += 1;
        let flags = rec.flags();
        if flags.is_unmapped() {
            res.unmapped += 1;
            continue;
        }
        if flags.is_secondary() || flags.is_supplementary() {
            res.secondary_or_supplementary += 1;
            continue;
        }
        if flags.is_qc_fail() {
            continue;
        }
        if !settings.count_multimapping && nh(&rec) > 1 {
            res.multimapping += 1;
            continue;
        }
        let mapq = rec.mapping_quality().map(|q| q.get()).unwrap_or(255);
        if mapq != 255 && mapq < settings.min_mapq {
            res.low_mapq += 1;
            continue;
        }
        let ri = match rec.reference_sequence_id() {
            Some(Ok(i)) => i,
            _ => continue,
        };
        let Some(record) = sample.ref_to_record.get(ri).copied().flatten() else {
            res.on_unknown_sequence += 1;
            continue;
        };
        let Some(al) = aligned(&rec).map_err(|e| e.to_string())? else { continue };
        let mut blocks = al.blocks;
        blocks.extend(al.deletions.iter().copied());
        let strand = fragment_strand(flags);
        let paired_mate = flags.is_segmented()
            && !flags.is_mate_unmapped()
            && rec.mate_reference_sequence_id().and_then(|r| r.ok()) == Some(ri);
        if paired_mate {
            res.paired = true;
            let key = rec.name().map(|n| n.to_vec()).unwrap_or_default();
            if let Some(p) = pending.remove(&key) {
                assign(record, &[(&p.blocks, p.strand), (&blocks, strand)], &mut res);
            } else {
                pending.insert(key, Pending { record, blocks, strand });
            }
        } else {
            if flags.is_segmented() {
                res.paired = true;
            }
            assign(record, &[(&blocks, strand)], &mut res);
        }
        if n % 65_536 == 0 {
            if sample.cancel.load(Ordering::Relaxed) || sample.generation.load(Ordering::SeqCst) != generation {
                return Err("cancelled".into());
            }
            let pos = bytes_read.load(Ordering::Relaxed);
            sample
                .progress
                .store(((pos as f64 / file_len as f64) * 1000.0).min(999.0) as u32, Ordering::Relaxed);
        }
    }
    // mates whose partner never appeared (filtered out or missing): count alone
    for p in pending.into_values() {
        assign(p.record, &[(&p.blocks, p.strand)], &mut res);
    }
    let tot = sense + antisense;
    res.sense_fraction = if tot > 0 { sense as f64 / tot as f64 } else { 0.5 };
    res.inferred_library = if tot < 100 {
        Library::Unstranded
    } else if res.sense_fraction > 0.75 {
        Library::Forward
    } else if res.sense_fraction < 0.25 {
        Library::Reverse
    } else {
        Library::Unstranded
    };
    let li = res.inferred_library.index();
    let mut by_kind: HashMap<String, u64> = HashMap::new();
    for (i, &c) in res.counts[li].iter().enumerate() {
        if c > 0 {
            let k = &g.features[model.features[i] as usize].kind;
            *by_kind.entry(k.clone()).or_default() += c as u64;
        }
    }
    let mut by_kind: Vec<(String, u64)> = by_kind.into_iter().collect();
    by_kind.sort_by(|a, b| b.1.cmp(&a.1));
    res.by_kind = by_kind;
    sample.progress.store(1000, Ordering::Relaxed);
    Ok(res)
}

/// Mean depth per bin over [start, end), split by fragment strand.
pub fn coverage(sample: &Sample, g: &Genome, record: usize, start: u64, end: u64, bins: usize) -> Result<(Vec<f32>, Vec<f32>), String> {
    let bins = bins.clamp(1, 20_000);
    let len = g.records.get(record).ok_or("no such record")?.length;
    let end = end.min(len);
    let start = start.min(end);
    let span = (end - start).max(1);
    let mut fw = vec![0f32; bins];
    let mut rv = vec![0f32; bins];
    let per_bin = span as f64 / bins as f64;
    if per_bin >= BIN as f64 {
        let res = sample.result().ok_or("analysis not finished yet")?;
        let (cf, cr) = &res.coverage[record];
        for i in 0..bins {
            let a = start as f64 + per_bin * i as f64;
            let b = a + per_bin;
            let (ba, bb) = ((a / BIN as f64) as usize, ((b / BIN as f64).ceil() as usize).min(cf.len()));
            let (mut sf, mut sr) = (0u64, 0u64);
            for k in ba..bb {
                sf += cf[k] as u64;
                sr += cr[k] as u64;
            }
            let width = ((bb.saturating_sub(ba)) as u64 * BIN).max(1) as f32;
            fw[i] = sf as f32 / width;
            rv[i] = sr as f32 / width;
        }
        return Ok((fw, rv));
    }
    // fine resolution: per-base depth from the BAM
    let Some(region) = sample.region(record, start, end) else {
        return Ok((fw, rv));
    };
    let settings = *sample.settings.lock().unwrap();
    let n = span as usize;
    let mut df = vec![0u32; n];
    let mut dr = vec![0u32; n];
    let mut reader = sample.reader().map_err(|e| e.to_string())?;
    let q = reader.query(&sample.header, &sample.index, &region).map_err(|e| e.to_string())?;
    for result in q.records() {
        let rec = result.map_err(|e| e.to_string())?;
        let flags = rec.flags();
        if flags.is_unmapped() || flags.is_secondary() || flags.is_supplementary() || flags.is_qc_fail() {
            continue;
        }
        if !settings.count_multimapping && nh(&rec) > 1 {
            continue;
        }
        let mapq = rec.mapping_quality().map(|q| q.get()).unwrap_or(255);
        if mapq != 255 && mapq < settings.min_mapq {
            continue;
        }
        let Some(al) = aligned(&rec).map_err(|e| e.to_string())? else { continue };
        let d = if fragment_strand(flags) == Strand::Reverse { &mut dr } else { &mut df };
        for (s, e) in al.blocks {
            let a = s.max(start);
            let b = e.min(end);
            for p in a..b {
                d[(p - start) as usize] += 1;
            }
        }
    }
    for i in 0..bins {
        let a = (i as f64 * per_bin) as usize;
        let b = (((i + 1) as f64 * per_bin) as usize).max(a + 1).min(n);
        if a >= n {
            break;
        }
        let w = (b - a) as f32;
        fw[i] = df[a..b].iter().map(|&x| x as f32).sum::<f32>() / w;
        rv[i] = dr[a..b].iter().map(|&x| x as f32).sum::<f32>() / w;
    }
    Ok((fw, rv))
}

#[derive(Serialize)]
pub struct ReadView {
    /// start, end (0-based half-open)
    pub s: u64,
    pub e: u64,
    /// fragment strand: 1 / -1
    pub st: i8,
    pub mq: u8,
    /// aligned blocks
    pub b: Vec<(u64, u64)>,
    /// mismatches: (position, base)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mm: Vec<(u64, char)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub del: Vec<(u64, u64)>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ins: Vec<u64>,
    /// multi-mapping (NH > 1)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub multi: bool,
    /// read 2 of a pair
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub r2: bool,
}

/// Reads overlapping [start, end) for display, with mismatches against the
/// genome sequence. Returns (reads, total seen) — evenly sampled to `limit`.
pub fn reads(sample: &Sample, g: &Genome, record: usize, start: u64, end: u64, limit: usize) -> Result<(Vec<ReadView>, usize), String> {
    let Some(region) = sample.region(record, start, end) else {
        return Ok((Vec::new(), 0));
    };
    let seq = &g.records[record].sequence;
    let mut reader = sample.reader().map_err(|e| e.to_string())?;
    let q = reader.query(&sample.header, &sample.index, &region).map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for result in q.records() {
        let rec = result.map_err(|e| e.to_string())?;
        let flags = rec.flags();
        if flags.is_unmapped() || flags.is_secondary() || flags.is_supplementary() {
            continue;
        }
        let Some(al) = aligned(&rec).map_err(|e| e.to_string())? else { continue };
        let read_seq = rec.sequence();
        let mut mm = Vec::new();
        if !seq.is_empty() && !read_seq.is_empty() {
            for (k, &(s, e)) in al.blocks.iter().enumerate() {
                let off = al.block_read_offsets[k];
                for p in s..e {
                    let rb = read_seq.get(off + (p - s) as usize).unwrap_or(b'N').to_ascii_uppercase();
                    let gb = seq.get(p as usize).copied().unwrap_or(b'N');
                    if rb != gb && rb != b'N' && gb != b'N' {
                        mm.push((p, rb as char));
                    }
                }
            }
        }
        let end_pos = al
            .blocks
            .iter()
            .map(|b| b.1)
            .chain(al.deletions.iter().map(|d| d.1))
            .max()
            .unwrap_or(al.start);
        all.push(ReadView {
            s: al.start,
            e: end_pos,
            st: fragment_strand(flags).as_i8(),
            mq: rec.mapping_quality().map(|q| q.get()).unwrap_or(255),
            b: al.blocks,
            mm,
            del: al.deletions,
            ins: al.insertions,
            multi: nh(&rec) > 1,
            r2: flags.is_segmented() && flags.is_last_segment(),
        });
    }
    let total = all.len();
    if total > limit && limit > 0 {
        // even sample across the region
        let mut slots: Vec<Option<ReadView>> = all.into_iter().map(Some).collect();
        let picked = (0..limit).filter_map(|k| slots[k * total / limit].take()).collect();
        return Ok((picked, total));
    }
    Ok((all, total))
}

/// SAF annotation (featureCounts format) of the counted features.
pub fn saf(g: &Genome, model: &CountModel) -> String {
    let mut out = String::from("GeneID\tChr\tStart\tEnd\tStrand\n");
    for (i, &fid) in model.features.iter().enumerate() {
        let f = &g.features[fid as usize];
        let id = feature_label(f);
        let chr = &g.records[f.record as usize].name;
        let st = match f.location.strand() {
            Strand::Forward => "+",
            Strand::Reverse => "-",
            Strand::Unknown => ".",
        };
        for &(a, b) in &model.spans[i] {
            out.push_str(&format!("{}\t{}\t{}\t{}\t{}\n", id, chr, a + 1, b, st));
        }
    }
    out
}

/// Unique label of a counted feature: locus_tag, else name + id.
pub fn feature_label(f: &crate::model::Feature) -> String {
    f.qualifier("locus_tag")
        .or(f.qualifier("ID"))
        .map(|s| s.to_string())
        .unwrap_or_else(|| format!("{}_{}", f.name, f.id))
}

/// Run the scan of `sample` on a background thread.
pub fn spawn_scan(sample: Arc<Sample>, genome: Arc<crate::api::LoadedGenome>) {
    // A scan may be asked again (new settings, edited genes) while the previous
    // one is still reading the file: only the latest may publish its result,
    // otherwise old counts could replace the new ones.
    let mine = sample.generation.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let r = scan(&sample, &genome.genome, &genome.count_model);
        let mut st = sample.state.lock().unwrap();
        if sample.generation.load(Ordering::SeqCst) != mine {
            return;
        }
        *st = match r {
            Ok(r) => ScanState::Done(Arc::new(r)),
            Err(e) => ScanState::Failed(e),
        };
    });
}
#[cfg(test)]
mod reference_audit_tests {
    use super::*;

    fn record(name: &str, accession: &str, version: &str, length: u64) -> Record {
        Record { name: name.into(), accession: accession.into(), version: version.into(), length, ..Record::default() }
    }

    #[test]
    fn exact_match_checks_length_without_guessing_by_length() {
        let genome = [record("contig", "ACC", "ACC.2", 500), record("elsewhere", "", "", 400)];
        let refs = [("contig".into(), 400), ("unknown".into(), 500), ("ACC.1".into(), 500), ("ACC.2".into(), 500)];
        let (hits, audit) = match_references(&genome, &refs);
        assert_eq!(hits, [None, None, None, Some(0)]);
        assert_eq!(audit[0].status, "length_mismatch");
        assert_eq!(audit[0].contig_length, Some(500));
        assert_eq!(audit[1].status, "unmatched");
        assert_eq!(audit[2].status, "unmatched");
        assert_eq!(audit[3].status, "exact");
    }

    #[test]
    fn bare_alias_must_be_unique_and_duplicate_bam_refs_are_excluded() {
        let genome = [record("ctg1", "ACC", "ACC.1", 500), record("ctg2", "ACC", "ACC.2", 500),
            record("ctg3", "", "HIT.1", 100), record("ctg4", "DUP", "DUP.1", 150)];
        let refs = [("ACC".into(), 500), ("HIT".into(), 100), ("DUP".into(), 150), ("ctg4".into(), 150)];
        let (hits, audit) = match_references(&genome, &refs);
        assert_eq!(hits, [None, Some(2), None, None]);
        assert_eq!(audit[0].status, "ambiguous");
        assert_eq!(audit[1].status, "unversioned");
        assert_eq!(audit[2].status, "duplicate_mapping");
        assert_eq!(audit[3].status, "duplicate_mapping");
    }
}
