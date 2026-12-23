//! Predictions of regulatory elements and transcription units in bacterial
//! genomes: ribosome binding sites, σ70 promoters, rho-independent
//! terminators, operons (optionally supported by RNA-seq) and motif search.
//!
//! The methods are deliberately simple, transparent rules (consensus
//! matching, hairpin energy estimate, intergenic distance) so that every
//! prediction can be explained to the user. They are screening tools, not a
//! replacement for dedicated software.

use serde::Serialize;

use crate::bam::{feature_label, CountModel, Library, BIN};
use crate::model::{Genome, Strand};
use crate::seq::reverse_complement;
use crate::transcripts::SampleCov;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Gene {
    pub id: u32,
    pub label: String,
    pub record: usize,
    pub start: u64,
    pub end: u64,
    pub strand: i8,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rbs {
    pub gene: usize,
    /// matched sequence (transcript strand), empty when none
    pub site: String,
    /// genome coordinates of the site
    pub start: u64,
    pub end: u64,
    /// matches to AGGAGG (0–6)
    pub score: u8,
    /// bases between the site and the start codon
    pub spacing: i32,
    pub start_codon: String,
    /// "strong", "weak", "none"
    pub strength: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Promoter {
    /// gene downstream
    pub gene: usize,
    pub record: usize,
    pub strand: i8,
    /// genome coordinates of the -35 and -10 boxes (0-based start)
    pub box35: u64,
    pub box10: u64,
    pub seq35: String,
    pub seq10: String,
    pub spacer: u32,
    /// 0–12 matches to TTGACA + TATAAT, minus spacer penalty
    pub score: f32,
    /// distance from the -10 box to the start codon
    pub distance: u64,
    pub extended: bool,
    /// found next to the transcript start read from RNA-seq coverage
    pub at_transcript_start: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Terminator {
    /// gene upstream
    pub gene: usize,
    pub record: usize,
    pub strand: i8,
    pub start: u64,
    pub end: u64,
    pub stem: u32,
    pub loop_len: u32,
    /// estimated hairpin free energy, kcal/mol (more negative = more stable)
    pub dg: f32,
    /// T (U in RNA) in the 8 bases after the hairpin
    pub tail_t: u32,
    /// hairpin and tail on the transcript strand, with the stem in uppercase
    pub structure: String,
    /// distance from the gene end
    pub distance: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub left: usize,
    pub right: usize,
    pub distance: i64,
    /// mean RNA-seq depth in the gap relative to the weaker of the two genes; None without samples
    pub rna_ratio: Option<f64>,
    pub terminator: bool,
    pub same_operon: bool,
    /// short reason in words
    pub reason: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Operon {
    pub record: usize,
    pub strand: i8,
    pub start: u64,
    pub end: u64,
    pub genes: Vec<usize>,
    /// "rna-seq" when every link is supported by coverage, "distance" otherwise
    pub evidence: &'static str,
}

/// A transcription unit: one gene or one operon, with the ends of the
/// transcript read from the RNA-seq coverage when there is enough of it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Unit {
    pub record: usize,
    pub strand: i8,
    /// from the first to the last gene
    pub start: u64,
    pub end: u64,
    pub genes: Vec<usize>,
    /// transcript ends from coverage (None: no RNA-seq, or too few reads)
    pub tx_start: Option<u64>,
    pub tx_end: Option<u64>,
    pub utr5: Option<u32>,
    pub utr3: Option<u32>,
    /// the coverage still continued where the search stopped (next gene or 600 bp)
    pub open5: bool,
    pub open3: bool,
    /// mean coverage of the genes, per million fragments, mean of the samples
    pub depth: Option<f64>,
}

/// How far the search for the transcript ends goes beyond the genes.
const UTR_MAX: u64 = 600;

fn units_of(genes: &[Gene], operons: &[Operon], samples: &[SampleCov]) -> Vec<Unit> {
    let mut in_operon = vec![false; genes.len()];
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for o in operons {
        for &g in &o.genes {
            in_operon[g] = true;
        }
        groups.push(o.genes.clone());
    }
    groups.extend((0..genes.len()).filter(|&i| !in_operon[i]).map(|i| vec![i]));
    let stranded = samples.iter().any(|s| !matches!(s.library, Library::Unstranded));
    let ns = samples.len().max(1) as f64;
    let mean_fragments = samples.iter().map(|s| s.fragments as f64).sum::<f64>() / ns;
    let mut units: Vec<Unit> = groups
        .into_iter()
        .map(|gs| {
            let (first, strand) = (&genes[gs[0]], genes[gs[0]].strand);
            let start = gs.iter().map(|&i| genes[i].start).min().unwrap();
            let end = gs.iter().map(|&i| genes[i].end).max().unwrap();
            let mut u = Unit { record: first.record, strand, start, end, genes: gs, tx_start: None, tx_end: None, utr5: None, utr3: None, open5: false, open3: false, depth: None };
            if samples.is_empty() || strand == 0 {
                return u;
            }
            let covered: u64 = u.genes.iter().map(|&i| genes[i].end - genes[i].start).sum();
            let body = u.genes.iter().map(|&i| depth(samples, u.record, genes[i].start, genes[i].end, strand) * (genes[i].end - genes[i].start) as f64).sum::<f64>() / covered.max(1) as f64 / ns;
            u.depth = Some(body);
            // too few reads to see where the transcript ends: less than about 5 reads deep, all samples together
            if body * ns * mean_fragments / 1e6 < 5.0 {
                return u;
            }
            let level = body * ns * 0.2;
            // the nearest other gene on each side stops the search (same strand only, when the library tells the strands apart)
            let other = |x: &&Gene| x.record == u.record && (!stranded || x.strand == strand);
            let left_wall = genes.iter().filter(other).filter(|x| x.end <= start).map(|x| x.end).max().unwrap_or(0).max(start.saturating_sub(UTR_MAX));
            let right_wall = genes.iter().filter(other).filter(|x| x.start >= end).map(|x| x.start).min().unwrap_or(u64::MAX).min(end + UTR_MAX);
            let (mut lo, mut hi) = (start, end);
            while lo >= left_wall + BIN && depth(samples, u.record, lo - BIN, lo, strand) >= level {
                lo -= BIN;
            }
            let open_left = lo < left_wall + BIN && lo > 0 && depth(samples, u.record, lo.saturating_sub(BIN), lo, strand) >= level;
            while hi + BIN <= right_wall && depth(samples, u.record, hi, hi + BIN, strand) >= level {
                hi += BIN;
            }
            let open_right = hi + BIN > right_wall && depth(samples, u.record, hi, hi + BIN, strand) >= level;
            u.tx_start = Some(lo);
            u.tx_end = Some(hi);
            let (l, r) = ((start - lo) as u32, (hi - end) as u32);
            if strand > 0 {
                (u.utr5, u.utr3, u.open5, u.open3) = (Some(l), Some(r), open_left, open_right);
            } else {
                (u.utr5, u.utr3, u.open5, u.open3) = (Some(r), Some(l), open_right, open_left);
            }
            u
        })
        .collect();
    units.sort_by_key(|u| (u.record, u.start));
    units
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Predictions {
    pub genes: Vec<Gene>,
    pub rbs: Vec<Rbs>,
    pub promoters: Vec<Promoter>,
    pub terminators: Vec<Terminator>,
    pub links: Vec<Link>,
    pub operons: Vec<Operon>,
    pub units: Vec<Unit>,
    pub used_rna_seq: bool,
}

fn matches(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).filter(|(x, y)| x == y).count()
}

/// Subsequence of record `r` on the given strand, 5'→3' of that strand.
/// `lo..hi` are forward coordinates, clipped to the record.
fn strand_seq(seq: &[u8], lo: i64, hi: i64, strand: Strand) -> (Vec<u8>, u64) {
    let lo = lo.clamp(0, seq.len() as i64) as usize;
    let hi = hi.clamp(0, seq.len() as i64) as usize;
    if hi <= lo {
        return (Vec::new(), lo as u64);
    }
    let s = &seq[lo..hi];
    (if strand == Strand::Reverse { reverse_complement(s) } else { s.to_vec() }, lo as u64)
}

/// Convert an offset in a strand sequence taken from forward `lo..hi` back to forward coordinates.
fn to_fwd(lo: u64, hi: u64, off: usize, len: usize, strand: Strand) -> (u64, u64) {
    if strand == Strand::Reverse {
        (hi - (off + len) as u64, hi - off as u64)
    } else {
        (lo + off as u64, lo + (off + len) as u64)
    }
}

fn genes_of(g: &Genome, model: &CountModel) -> Vec<Gene> {
    let mut v: Vec<Gene> = model
        .features
        .iter()
        .filter(|&&fid| !g.features[fid as usize].location.wraps_origin())
        .map(|&fid| {
            let f = &g.features[fid as usize];
            Gene {
                id: f.id,
                label: feature_label(f),
                record: f.record as usize,
                start: f.location.min_start(),
                end: f.location.max_end(),
                strand: f.location.strand().as_i8(),
                kind: f.kind.clone(),
            }
        })
        .filter(|x| x.strand != 0 && x.end > x.start && x.end - x.start < 100_000)
        .collect();
    v.sort_by_key(|x| (x.record, x.start));
    v
}

const SD: &[u8] = b"AGGAGG";

pub(crate) fn rbs_for(seq: &[u8], gene: &Gene, gi: usize) -> Rbs {
    let strand = if gene.strand < 0 { Strand::Reverse } else { Strand::Forward };
    // window from -21 to -4 relative to the start codon, on the gene strand
    let (lo, hi) = if strand == Strand::Forward {
        (gene.start as i64 - 21, gene.start as i64 - 3)
    } else {
        (gene.end as i64 + 3, gene.end as i64 + 21)
    };
    let (w, wlo) = strand_seq(seq, lo, hi, strand);
    let whi = wlo + w.len() as u64;
    let sc = if strand == Strand::Forward {
        seq.get(gene.start as usize..gene.start as usize + 3).map(|x| x.to_vec()).unwrap_or_default()
    } else {
        // `get`: an annotation may run past the end of the sequence in a damaged file
        (gene.end as usize).checked_sub(3).and_then(|a| seq.get(a..gene.end as usize)).map(reverse_complement).unwrap_or_default()
    };
    let mut best = (0usize, 0usize);
    for i in 0..w.len().saturating_sub(SD.len() - 1) {
        let m = matches(&w[i..i + 6], SD);
        // prefer the GGAGG core and sites closer to the optimal spacing (~7)
        if m > best.0 || (m == best.0 && m > 0 && (w.len() as i64 - (i + 6) as i64 - 7).abs() < (w.len() as i64 - (best.1 + 6) as i64 - 7).abs()) {
            best = (m, i);
        }
    }
    let (score, off) = best;
    let strength = if score >= 5 { "strong" } else if score == 4 { "weak" } else { "none" };
    let (s, e) = to_fwd(wlo, whi, off, 6, strand);
    Rbs {
        gene: gi,
        site: if score >= 4 { String::from_utf8_lossy(&w[off..off + 6]).to_string() } else { String::new() },
        start: s,
        end: e,
        score: score as u8,
        spacing: (w.len() as i32 - (off + 6) as i32) + 3,
        start_codon: String::from_utf8_lossy(&sc).to_string(),
        strength,
    }
}

const BOX35: &[u8] = b"TTGACA";
const BOX10: &[u8] = b"TATAAT";

/// Best σ70 promoter in the upstream region of a gene (on its strand).
fn promoter_for(seq: &[u8], gene: &Gene, gi: usize, upstream_limit: i64) -> Option<Promoter> {
    let span = upstream_limit.clamp(40, 300);
    let (lo, hi) = if gene.strand >= 0 { (gene.start as i64 - span, gene.start as i64 + 3) } else { (gene.end as i64 - 3, gene.end as i64 + span) };
    promoter_in(seq, gene, gi, lo, hi)
}

/// Best sigma-70-like promoter in a window (forward coordinates) upstream of a gene.
fn promoter_in(seq: &[u8], gene: &Gene, gi: usize, lo: i64, hi: i64) -> Option<Promoter> {
    let strand = if gene.strand < 0 { Strand::Reverse } else { Strand::Forward };
    let (w, wlo) = strand_seq(seq, lo, hi, strand);
    let whi = wlo + w.len() as u64;
    if w.len() < 40 {
        return None;
    }
    let mut best: Option<(f32, usize, usize, bool)> = None;
    for i10 in 22..w.len().saturating_sub(6) {
        let m10 = matches(&w[i10..i10 + 6], BOX10);
        // the first T and A of TATAAT and the final T are the most conserved
        if m10 < 4 || w[i10 + 1] != b'A' || w[i10 + 5] != b'T' {
            continue;
        }
        // extended -10: TG just upstream of the box
        let ext = i10 >= 2 && &w[i10 - 2..i10] == b"TG";
        for spacer in 15..=19usize {
            if i10 < spacer + 6 {
                continue;
            }
            let i35 = i10 - spacer - 6;
            let m35 = matches(&w[i35..i35 + 6], BOX35);
            let pen = (spacer as f32 - 17.0).abs() * 0.5;
            let score = m10 as f32 + m35 as f32 - pen + if ext { 1.0 } else { 0.0 };
            if (m35 >= 3 || ext) && score >= 8.5 && best.is_none_or(|b| score > b.0) {
                best = Some((score, i35, i10, ext));
            }
        }
    }
    let (score, i35, i10, ext) = best?;
    let (b35, _) = to_fwd(wlo, whi, i35, 6, strand);
    let (b10, _) = to_fwd(wlo, whi, i10, 6, strand);
    // from the end of the -10 box to the start codon
    let distance = if gene.strand >= 0 { gene.start.saturating_sub(b10 + 6) } else { b10.saturating_sub(gene.end) };
    Some(Promoter {
        gene: gi,
        record: gene.record,
        strand: gene.strand,
        box35: b35,
        box10: b10,
        seq35: String::from_utf8_lossy(&w[i35..i35 + 6]).to_string(),
        seq10: String::from_utf8_lossy(&w[i10..i10 + 6]).to_string(),
        spacer: (i10 - i35 - 6) as u32,
        score,
        distance,
        extended: ext,
        at_transcript_start: false,
    })
}

fn pair_energy(a: u8, b: u8) -> Option<f32> {
    match (a, b) {
        (b'G', b'C') | (b'C', b'G') => Some(-3.0),
        (b'A', b'T') | (b'T', b'A') => Some(-2.0),
        (b'G', b'T') | (b'T', b'G') => Some(-1.0),
        _ => None,
    }
}

/// Best rho-independent terminator in `w` (transcript strand). Returns
/// (offset of hairpin start, stem, loop, dG, tail T, total length).
/// Only hairpins followed (within 2 bases) by a T-rich tract are tried.
fn find_terminator(w: &[u8]) -> Option<(usize, u32, u32, f32, u32, usize)> {
    let n = w.len();
    let mut best: Option<(usize, u32, u32, f32, u32, usize, f32)> = None;
    let mut tried = std::collections::HashSet::new();
    for p in 0..n.saturating_sub(5) {
        let tail = &w[p..(p + 8).min(n)];
        let tail_t = tail.iter().filter(|&&b| b == b'T').count() as u32;
        let first4 = tail.iter().take(4).filter(|&&b| b == b'T').count();
        if tail_t < 4 || first4 < 2 || w[p] != b'T' {
            continue;
        }
        for gap in 0..=2usize {
            let Some(r_end) = p.checked_sub(gap) else { continue };
            if !tried.insert(r_end) {
                continue;
            }
            for loop_len in 3..=8usize {
                for st in 4..=16usize {
                    let Some(left) = r_end.checked_sub(2 * st + loop_len) else { break };
                    let mut dg = 0f32;
                    let mut gc = 0usize;
                    let mut mism = 0;
                    let mut ok = true;
                    for k in 0..st {
                        match pair_energy(w[left + k], w[r_end - 1 - k]) {
                            Some(e) => {
                                dg += e;
                                if e <= -3.0 {
                                    gc += 1;
                                }
                            }
                            None => {
                                mism += 1;
                                dg += 1.5;
                                if mism > 1 || k == 0 || k + 1 == st {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                    }
                    if !ok {
                        continue;
                    }
                    let loop_pen = if loop_len <= 4 { 4.5 } else { 4.0 + 0.3 * (loop_len as f32 - 4.0) };
                    let total = dg + loop_pen;
                    let t_after = w[r_end..(r_end + 8).min(n)].iter().filter(|&&b| b == b'T').count() as u32;
                    if total <= -8.0 && t_after >= 4 && gc * 2 >= st - mism {
                        let score = total - t_after as f32 * 0.6;
                        if best.is_none_or(|b| score < b.6) {
                            best = Some((left, st as u32, loop_len as u32, total, t_after, (r_end + 8).min(n) - left, score));
                        }
                    }
                }
            }
        }
    }
    best.map(|b| (b.0, b.1, b.2, b.3, b.4, b.5))
}

fn terminator_for(seq: &[u8], gene: &Gene, gi: usize, downstream_limit: i64) -> Option<Terminator> {
    let strand = if gene.strand < 0 { Strand::Reverse } else { Strand::Forward };
    let span = downstream_limit.clamp(30, 200);
    let (lo, hi) = if strand == Strand::Forward {
        (gene.end as i64 - 20, gene.end as i64 + span)
    } else {
        (gene.start as i64 - span, gene.start as i64 + 20)
    };
    let (w, wlo) = strand_seq(seq, lo, hi, strand);
    let whi = wlo + w.len() as u64;
    let (off, stem, loop_len, dg, tail_t, len) = find_terminator(&w)?;
    let len = len.min(w.len() - off);
    let (s, e) = to_fwd(wlo, whi, off, len, strand);
    let mut structure = String::new();
    for (k, &b) in w[off..off + len].iter().enumerate() {
        let in_stem = k < stem as usize || (k >= (stem + loop_len) as usize && k < (2 * stem + loop_len) as usize);
        structure.push(if in_stem { b as char } else { (b as char).to_ascii_lowercase() });
    }
    Some(Terminator {
        gene: gi,
        record: gene.record,
        strand: gene.strand,
        start: s,
        end: e,
        stem,
        loop_len,
        dg,
        tail_t,
        structure,
        distance: off as i64 - 20,
    })
}

/// Mean transcript-strand depth per million fragments over `lo..hi`, averaged over samples.
pub(crate) fn depth(samples: &[SampleCov], record: usize, lo: u64, hi: u64, strand: i8) -> f64 {
    if hi <= lo || samples.is_empty() {
        return 0.0;
    }
    let (a, b) = ((lo / BIN) as usize, (hi.div_ceil(BIN)) as usize);
    let mut tot = 0.0;
    for s in samples {
        let Some((fw, rv)) = s.coverage.get(record) else { continue };
        let arr = match (s.library, strand) {
            (Library::Reverse, 1) | (Library::Forward, -1) => Some(rv),
            (Library::Reverse, -1) | (Library::Forward, 1) => Some(fw),
            _ => None,
        };
        let mut sum = 0u64;
        for i in a..b.min(fw.len()) {
            sum += match arr {
                Some(x) => x[i] as u64,
                None => fw[i] as u64 + rv[i] as u64,
            };
        }
        let bases = ((b.min(fw.len())).saturating_sub(a) as u64 * BIN).max(1) as f64;
        tot += sum as f64 / bases * 1e6 / s.fragments.max(1) as f64;
    }
    tot / samples.len() as f64
}

pub fn predict(g: &Genome, model: &CountModel, samples: &[SampleCov]) -> Predictions {
    let genes = genes_of(g, model);
    let mut rbs = Vec::new();
    let mut promoters = Vec::new();
    let mut terminators = Vec::new();
    let mut links = Vec::new();
    let mut operons = Vec::new();
    let n = genes.len();
    for (gi, gene) in genes.iter().enumerate() {
        let seq = &g.records[gene.record].sequence;
        if seq.is_empty() {
            continue;
        }
        // neighbours in genome order on the same record, to bound the searches
        let prev_end = genes[..gi].iter().rev().find(|x| x.record == gene.record).map(|x| x.end as i64);
        let next_start = genes[gi + 1..].iter().find(|x| x.record == gene.record).map(|x| x.start as i64);
        let (up_room, down_room) = if gene.strand > 0 {
            (prev_end.map(|p| gene.start as i64 - p).unwrap_or(300), next_start.map(|s| s - gene.end as i64).unwrap_or(200))
        } else {
            (next_start.map(|s| s - gene.end as i64).unwrap_or(300), prev_end.map(|p| gene.start as i64 - p).unwrap_or(200))
        };
        if gene.kind == "CDS" {
            rbs.push(rbs_for(seq, gene, gi));
        }
        // promoters only where there is an intergenic region of reasonable size
        if up_room >= 40 {
            if let Some(p) = promoter_for(seq, gene, gi, up_room + 20) {
                promoters.push(p);
            }
        }
        if down_room >= 15 {
            if let Some(t) = terminator_for(seq, gene, gi, down_room.min(200) + 10) {
                terminators.push(t);
            }
        }
    }
    // operons: consecutive genes on the same strand with no gene between them
    let used_rna = !samples.is_empty() && samples.iter().any(|s| s.library != Library::Unstranded);
    let gene_depth: Vec<f64> = if used_rna {
        genes.iter().map(|x| depth(samples, x.record, x.start, x.end, x.strand)).collect()
    } else {
        Vec::new()
    };
    let term_between = |a: &Gene, b: &Gene| -> bool {
        let (lo, hi) = (a.end.min(b.end), b.start.max(a.start));
        terminators.iter().any(|t| t.record == a.record && t.strand == a.strand && t.start >= lo.saturating_sub(10) && t.end <= hi + 10 && t.dg <= -10.0)
    };
    let mut current: Vec<usize> = Vec::new();
    let mut all_rna = true;
    for i in 0..n {
        if i + 1 < n {
            let (a, b) = (&genes[i], &genes[i + 1]);
            if a.record == b.record && a.strand == b.strand {
                let d = b.start as i64 - a.end as i64;
                let ratio = if used_rna && d > 0 {
                    // inner part of the gap: reads overhanging the gene ends do not count
                    let trim = (d as u64 / 3).min(30);
                    let gap = depth(samples, a.record, a.end + trim, b.start - trim, a.strand);
                    let weaker = gene_depth[i].min(gene_depth[i + 1]);
                    if weaker > 0.0 { Some(gap / weaker) } else { None }
                } else if used_rna {
                    Some(1.0)
                } else {
                    None
                };
                let term = term_between(a, b);
                let (same, reason) = match ratio {
                    Some(r) if r >= 0.3 && d <= 300 && !term => (true, format!("continuous RNA-seq coverage across the {} bp gap ({:.0}% of the weaker gene)", d.max(0), r * 100.0)),
                    Some(r) if r < 0.1 => (false, format!("coverage drops in the gap ({:.0}% of the weaker gene)", r * 100.0)),
                    _ if term => (false, "a strong terminator lies between the genes".into()),
                    _ if d <= 40 => (true, format!("genes {} bp apart (operon genes are usually closer than 40 bp)", d)),
                    _ => (false, format!("genes {} bp apart", d)),
                };
                links.push(Link { left: i, right: i + 1, distance: d, rna_ratio: ratio, terminator: term, same_operon: same, reason });
                if same {
                    if current.is_empty() {
                        current.push(i);
                    }
                    current.push(i + 1);
                    all_rna &= ratio.is_some_and(|r| r >= 0.3);
                    continue;
                }
            }
        }
        if current.len() >= 2 {
            let first = &genes[current[0]];
            let last = &genes[*current.last().unwrap()];
            operons.push(Operon {
                record: first.record,
                strand: first.strand,
                start: first.start.min(last.start),
                end: first.end.max(last.end),
                genes: current.clone(),
                evidence: if used_rna && all_rna { "rna-seq" } else { "distance" },
            });
        }
        current.clear();
        all_rna = true;
    }
    let units = units_of(&genes, &operons, samples);
    // where RNA-seq shows the start of a transcript, look for a promoter right there
    for u in &units {
        let (Some(lo), Some(hi)) = (u.tx_start, u.tx_end) else { continue };
        if u.open5 {
            continue;
        }
        let gi = if u.strand >= 0 { u.genes[0] } else { *u.genes.last().unwrap() };
        let seq = &g.records[u.record].sequence;
        if seq.is_empty() {
            continue;
        }
        // the -10 box ends about 7 bp before the start; the start itself is known to one step of 32 bp
        let (wlo, whi) = if u.strand >= 0 { (lo as i64 - 70, lo as i64 + 40) } else { (hi as i64 - 40, hi as i64 + 70) };
        if let Some(mut p) = promoter_in(seq, &genes[gi], gi, wlo, whi) {
            p.at_transcript_start = true;
            match promoters.iter_mut().find(|x| x.gene == gi && x.box10 == p.box10) {
                Some(x) => x.at_transcript_start = true,
                None => promoters.push(p),
            }
        }
    }
    Predictions { genes, rbs, promoters, terminators, links, operons, units, used_rna_seq: used_rna }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotifHit {
    pub record: usize,
    pub start: u64,
    pub end: u64,
    pub strand: i8,
    pub seq: String,
    pub mismatches: u32,
    /// nearest gene and position relative to it
    pub context: String,
    /// score with a matrix built from known sites, as % of the best possible score
    #[serde(skip_serializing_if = "Option::is_none")]
    pub score: Option<f32>,
}

fn iupac(c: u8) -> &'static [u8] {
    match c {
        b'A' => b"A",
        b'C' => b"C",
        b'G' => b"G",
        b'T' | b'U' => b"T",
        b'R' => b"AG",
        b'Y' => b"CT",
        b'S' => b"CG",
        b'W' => b"AT",
        b'K' => b"GT",
        b'M' => b"AC",
        b'B' => b"CGT",
        b'D' => b"AGT",
        b'H' => b"ACT",
        b'V' => b"ACG",
        _ => b"ACGT",
    }
}

/// Search an IUPAC pattern on both strands of every record.
pub fn motif_search(g: &Genome, model: &CountModel, pattern: &str, max_mm: u32, limit: usize) -> Result<(Vec<MotifHit>, usize), String> {
    let pat: Vec<u8> = pattern.trim().to_ascii_uppercase().bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if pat.len() < 4 || pat.len() > 60 {
        return Err("the motif must be 4 to 60 letters long".into());
    }
    if pat.iter().any(|b| !b"ACGTURYSWKMBDHVN".contains(b)) {
        return Err("use only IUPAC letters (A C G T R Y S W K M B D H V N)".into());
    }
    let sets: Vec<&[u8]> = pat.iter().map(|&c| iupac(c)).collect();
    let rc_pat: Vec<u8> = pat
        .iter()
        .rev()
        .map(|&c| match c {
            b'A' => b'T',
            b'T' | b'U' => b'A',
            b'C' => b'G',
            b'G' => b'C',
            b'R' => b'Y',
            b'Y' => b'R',
            b'K' => b'M',
            b'M' => b'K',
            b'B' => b'V',
            b'V' => b'B',
            b'D' => b'H',
            b'H' => b'D',
            x => x,
        })
        .collect();
    let rc_sets: Vec<&[u8]> = rc_pat.iter().map(|&c| iupac(c)).collect();
    let palindrome = rc_pat == pat;
    let genes = genes_of(g, model);
    let mut hits = Vec::new();
    let mut total = 0usize;
    let k = pat.len();
    for (ri, r) in g.records.iter().enumerate() {
        let s = &r.sequence;
        if s.len() < k {
            continue;
        }
        for i in 0..=s.len() - k {
            for (strand, sets) in [(1i8, &sets), (-1i8, &rc_sets)] {
                if strand < 0 && palindrome {
                    continue;
                }
                let mut mm = 0u32;
                for j in 0..k {
                    if !sets[j].contains(&s[i + j]) {
                        mm += 1;
                        if mm > max_mm {
                            break;
                        }
                    }
                }
                if mm > max_mm {
                    continue;
                }
                total += 1;
                if hits.len() >= limit {
                    continue;
                }
                let site = &s[i..i + k];
                let seq_txt = if strand < 0 { reverse_complement(site) } else { site.to_vec() };
                hits.push(MotifHit {
                    record: ri,
                    start: i as u64,
                    end: (i + k) as u64,
                    strand,
                    seq: String::from_utf8_lossy(&seq_txt).to_string(),
                    mismatches: mm,
                    context: context(&genes, ri, i as u64, (i + k) as u64),
                    score: None,
                });
            }
        }
    }
    Ok((hits, total))
}

/// Where a position lies relative to the genes: inside, or upstream of the nearest start.
/// Search with a position weight matrix built from aligned known sites of the
/// same length (for example the binding sites of a regulator). Each position
/// scores log2(frequency in the sites / frequency in the genome); a hit needs
/// at least `min_pct` % of the best possible score.
/// Returns the hits (best first), how many were found, and the consensus.
pub fn matrix_search(g: &Genome, model: &CountModel, sites: &[String], min_pct: f64, limit: usize) -> Result<(Vec<MotifHit>, usize, String), String> {
    let sites: Vec<Vec<u8>> = sites.iter().map(|x| x.trim().to_ascii_uppercase().bytes().filter(|b| b.is_ascii_alphabetic()).map(|b| if b == b'U' { b'T' } else { b }).collect::<Vec<u8>>()).filter(|x| !x.is_empty()).collect();
    if sites.len() < 2 {
        return Err("write at least two known sites, one per line".into());
    }
    let k = sites[0].len();
    if !(4..=60).contains(&k) {
        return Err("the sites must be 4 to 60 letters long".into());
    }
    if let Some((i, x)) = sites.iter().enumerate().find(|(_, x)| x.len() != k) {
        return Err(format!("the sites must have the same length (aligned): line 1 has {} letters, line {} has {}", k, i + 1, x.len()));
    }
    if sites.iter().flatten().any(|b| !b"ACGT".contains(b)) {
        return Err("the sites may contain only A, C, G and T".into());
    }
    let idx = |b: u8| match b {
        b'A' => 0usize,
        b'C' => 1,
        b'G' => 2,
        b'T' => 3,
        _ => 4,
    };
    // background: base composition of the genome (both strands, so A = T and C = G)
    let mut comp = [0f64; 5];
    for r in &g.records {
        for &b in &r.sequence {
            comp[idx(b)] += 1.0;
        }
    }
    let total = comp[..4].iter().sum::<f64>();
    if total == 0.0 {
        return Err("this genome has no sequence".into());
    }
    let (at, gc) = ((comp[0] + comp[3]) / total / 2.0, (comp[1] + comp[2]) / total / 2.0);
    let bg = [at, gc, gc, at];
    let n = sites.len() as f64;
    let mut pwm = vec![[0f64; 4]; k];
    let mut consensus = String::new();
    for j in 0..k {
        let mut c = [0f64; 4];
        for s in &sites {
            c[idx(s[j])] += 1.0;
        }
        for b in 0..4 {
            // pseudocount in proportion to the background, one site's worth in total
            pwm[j][b] = (((c[b] + bg[b]) / (n + 1.0)) / bg[b]).log2();
        }
        let best = (0..4).max_by(|&a, &b| c[a].partial_cmp(&c[b]).unwrap()).unwrap();
        let letter = b"ACGT"[best] as char;
        consensus.push(if c[best] / n >= 0.7 { letter } else { letter.to_ascii_lowercase() });
    }
    let max: f64 = pwm.iter().map(|c| c.iter().cloned().fold(f64::MIN, f64::max)).sum();
    let cut = max * (min_pct.clamp(40.0, 100.0) / 100.0);
    let genes = genes_of(g, model);
    let mut found: Vec<(f64, usize, usize, i8)> = Vec::new();
    for (ri, r) in g.records.iter().enumerate() {
        let s = &r.sequence;
        if s.len() < k {
            continue;
        }
        let codes: Vec<usize> = s.iter().map(|&b| idx(b)).collect();
        for i in 0..=s.len() - k {
            let (mut f, mut rv, mut ok) = (0f64, 0f64, true);
            for j in 0..k {
                let c = codes[i + j];
                if c > 3 {
                    ok = false;
                    break;
                }
                f += pwm[j][c];
                rv += pwm[k - 1 - j][3 - c];
            }
            if !ok {
                continue;
            }
            if f >= cut {
                found.push((f, ri, i, 1));
            }
            // a palindromic site scores the same on both strands: report it once
            if rv >= cut && !(f >= cut && (rv - f).abs() < 1e-9) {
                found.push((rv, ri, i, -1));
            }
        }
    }
    let total_hits = found.len();
    found.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap().then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
    found.truncate(limit);
    let hits = found
        .into_iter()
        .map(|(sc, ri, i, strand)| {
            let site = &g.records[ri].sequence[i..i + k];
            let txt = if strand < 0 { reverse_complement(site) } else { site.to_vec() };
            let mm = txt.iter().zip(consensus.bytes()).filter(|(a, b)| **a != b.to_ascii_uppercase()).count() as u32;
            MotifHit { record: ri, start: i as u64, end: (i + k) as u64, strand, seq: String::from_utf8_lossy(&txt).to_string(), mismatches: mm, context: context(&genes, ri, i as u64, (i + k) as u64), score: Some((100.0 * sc / max) as f32) }
        })
        .collect();
    Ok((hits, total_hits, consensus))
}

fn context(genes: &[Gene], record: usize, s: u64, e: u64) -> String {
    let mid = (s + e) / 2;
    let mut inside = None;
    let mut best_up: Option<(u64, &Gene)> = None;
    for gn in genes.iter().filter(|x| x.record == record) {
        if gn.start <= mid && mid < gn.end {
            inside = Some(gn);
        }
        // upstream of the gene start, on either strand
        if gn.strand > 0 && mid < gn.start {
            let d = gn.start - mid;
            if d <= 400 && best_up.is_none_or(|b| d < b.0) {
                best_up = Some((d, gn));
            }
        } else if gn.strand < 0 && mid >= gn.end {
            let d = mid - gn.end + 1;
            if d <= 400 && best_up.is_none_or(|b| d < b.0) {
                best_up = Some((d, gn));
            }
        }
    }
    match (inside, best_up) {
        (Some(gn), _) => format!("inside {}", gn.label),
        (None, Some((d, gn))) => format!("{} bp upstream of {}", d, gn.label),
        _ => "intergenic".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminator_found() {
        // stem GCCCGCC / GGCGGGC with a 4-base loop, then a U-tract
        let w = b"AAACAGCCCGCCTTCGGGCGGGCTTTTTTTAACG";
        let t = find_terminator(w).expect("terminator");
        assert!(t.1 >= 6, "stem {}", t.1);
        assert!(t.3 <= -10.0, "dg {}", t.3);
        assert!(t.4 >= 5);
        assert!(find_terminator(b"ATATATATATATATATATATATATATATATAT").is_none());
    }

    #[test]
    fn iupac_sets() {
        assert_eq!(iupac(b'R'), b"AG");
        assert_eq!(iupac(b'N'), b"ACGT");
    }
}
