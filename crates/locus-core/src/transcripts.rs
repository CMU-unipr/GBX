//! Transcribed regions outside the annotation ("unannotated transcripts").
//!
//! Works on the coverage summary of the samples (bins of `bam::BIN` bp per
//! fragment strand). Coverage is turned into transcript-strand depth using the
//! library type, normalised per million fragments and averaged over samples.
//! Bins covered by an annotated gene on the same strand are masked; runs of
//! remaining bins above a depth threshold become candidate regions, which are
//! classified as intergenic, antisense or UTR-like.

use serde::Serialize;

use crate::bam::{feature_label, CountModel, Library, BIN};
use crate::model::{Genome, Strand};
use crate::seq;

/// Coverage of one sample, as needed here.
pub struct SampleCov<'a> {
    pub coverage: &'a [(Vec<u32>, Vec<u32>)],
    pub library: Library,
    pub fragments: u64,
    /// index of the condition of the sample (into `Params::conditions`)
    pub group: usize,
}

#[derive(Debug, Clone)]
pub struct Params {
    /// minimum mean depth per million fragments; None = automatic
    pub min_depth: Option<f64>,
    /// minimum length in bp
    pub min_len: u64,
    /// at most this many regions are returned (the deepest)
    pub limit: usize,
    pub conditions: usize,
    pub genetic_code: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Region {
    pub record: usize,
    pub start: u64,
    pub end: u64,
    /// transcript strand: 1, -1, or 0 when the library is unstranded
    pub strand: i8,
    /// "intergenic", "antisense", "5utr", "3utr", "between" (UTR-like on both sides)
    pub class: &'static str,
    /// mean depth per million fragments, all samples
    pub depth: f64,
    /// highest bin depth per million fragments
    pub peak: f64,
    /// mean depth per condition
    pub by_condition: Vec<f64>,
    /// gene on the opposite strand overlapped (antisense)
    pub opposite: Option<String>,
    /// nearest annotated genes on the left and right, with distance in bp
    pub left: Option<(String, u64)>,
    pub right: Option<(String, u64)>,
    /// same-strand gene this region touches, for UTR-like regions
    pub adjacent: Option<String>,
    /// longest open reading frame starting with ATG/GTG/TTG on the region strand, in amino acids
    pub longest_orf: u32,
    /// other annotated features it overlaps (repeat, mobile element, regulatory, misc_feature...)
    pub overlaps: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Result {
    pub regions: Vec<Region>,
    pub threshold: f64,
    pub auto_threshold: bool,
    /// median depth of the bins outside genes (background)
    pub background: f64,
    pub stranded: bool,
    pub total_found: usize,
}

struct Gene {
    start: u64,
    end: u64,
    strand: Strand,
    label: String,
}

pub fn find(g: &Genome, model: &CountModel, samples: &[SampleCov], p: &Params) -> std::result::Result<Result, String> {
    if samples.is_empty() {
        return Err("no samples with results".into());
    }
    let stranded = samples.iter().all(|s| s.library != Library::Unstranded);
    let mut genes: Vec<Vec<Gene>> = (0..g.records.len()).map(|_| Vec::new()).collect();
    for &fid in &model.features {
        let f = &g.features[fid as usize];
        let rec = f.record as usize;
        for sp in &f.location.spans {
            genes[rec].push(Gene { start: sp.start, end: sp.end, strand: sp.strand, label: feature_label(f) });
        }
    }
    for gl in &mut genes {
        gl.sort_by_key(|x| x.start);
    }
    let nconds = p.conditions.max(1);
    let per_cond: Vec<usize> = (0..nconds).map(|c| samples.iter().filter(|s| s.group == c).count()).collect();

    // per record, per transcript strand (0 = +, 1 = -; unstranded uses 0 only):
    // normalised mean depth per bin and per condition
    struct Track {
        mean: Vec<f64>,
        cond: Vec<Vec<f64>>,
        mask: Vec<bool>,
    }
    let strands: &[Strand] = if stranded { &[Strand::Forward, Strand::Reverse] } else { &[Strand::Unknown] };
    let mut tracks: Vec<Vec<Track>> = Vec::with_capacity(g.records.len());
    let mut background_vals: Vec<f64> = Vec::new();
    // background per record: a contig with more noise needs a higher threshold
    let mut rec_background: Vec<(f64, usize)> = Vec::with_capacity(g.records.len());
    for (ri, r) in g.records.iter().enumerate() {
        let n = r.length.div_ceil(BIN) as usize;
        let mut per = Vec::new();
        for &ts in strands {
            let mut mean = vec![0f64; n];
            let mut cond = vec![vec![0f64; n]; nconds];
            for s in samples {
                let Some((fw, rv)) = s.coverage.get(ri) else { continue };
                let norm = 1e6 / (s.fragments.max(1) as f64) / BIN as f64;
                let k = 1.0 / samples.len() as f64;
                let kc = 1.0 / per_cond.get(s.group).copied().unwrap_or(1).max(1) as f64;
                for b in 0..n.min(fw.len()) {
                    let v = match (ts, s.library) {
                        (Strand::Forward, Library::Reverse) | (Strand::Reverse, Library::Forward) => rv[b],
                        (Strand::Reverse, Library::Reverse) | (Strand::Forward, Library::Forward) => fw[b],
                        _ => fw[b] + rv[b],
                    } as f64
                        * norm;
                    mean[b] += v * k;
                    if let Some(c) = cond.get_mut(s.group) {
                        c[b] += v * kc;
                    }
                }
            }
            // mask bins overlapping a gene on the same strand (any strand if unstranded)
            let mut mask = vec![false; n];
            for gn in &genes[ri] {
                if ts != Strand::Unknown && gn.strand != ts && gn.strand != Strand::Unknown {
                    continue;
                }
                let a = (gn.start / BIN) as usize;
                let b = (gn.end.div_ceil(BIN) as usize).min(n);
                for m in mask.iter_mut().take(b).skip(a) {
                    *m = true;
                }
            }
            for b in 0..n {
                if !mask[b] {
                    background_vals.push(mean[b]);
                }
            }
            per.push(Track { mean, cond, mask });
        }
        let mut rv: Vec<f64> = per.iter().flat_map(|t| t.mean.iter().zip(&t.mask).filter(|(_, m)| !**m).map(|(v, _)| *v)).collect();
        let nb = rv.len();
        rec_background.push((median(&mut rv), nb));
        tracks.push(per);
    }
    let background = median(&mut background_vals.clone());
    // automatic threshold: well above the typical depth outside genes
    let auto = p.min_depth.is_none();
    let threshold = p.min_depth.unwrap_or_else(|| {
        let mut v = background_vals;
        let p90 = quantile(&mut v, 0.90);
        (background * 5.0).max(p90).max(1.0)
    });
    let min_bins = (p.min_len.div_ceil(BIN)).max(2) as usize;

    let mut regions: Vec<Region> = Vec::new();
    for (ri, per) in tracks.iter().enumerate() {
        let rec = &g.records[ri];
        let n = rec.length.div_ceil(BIN) as usize;
        let (rb, nb) = rec_background[ri];
        let threshold = if nb >= 30 { threshold.max(rb * 4.0) } else { threshold };
        for (si, t) in per.iter().enumerate() {
            let ts = strands[si];
            let mut b = 0usize;
            while b < n {
                if t.mask[b] || t.mean[b] < threshold {
                    b += 1;
                    continue;
                }
                // extend, allowing a single-bin dip
                let a = b;
                let mut e = b + 1;
                while e < n && !t.mask[e] && (t.mean[e] >= threshold || (e + 1 < n && !t.mask[e + 1] && t.mean[e + 1] >= threshold && t.mean[e] >= threshold * 0.5)) {
                    e += 1;
                }
                b = e;
                if e - a < min_bins {
                    continue;
                }
                let start = a as u64 * BIN;
                let end = (e as u64 * BIN).min(rec.length);
                let len = (e - a) as f64;
                let depth = t.mean[a..e].iter().sum::<f64>() / len;
                let peak = t.mean[a..e].iter().cloned().fold(0.0, f64::max);
                let by_condition = t.cond.iter().map(|c| c[a..e].iter().sum::<f64>() / len).collect();
                let strand_i8 = match ts {
                    Strand::Forward => 1,
                    Strand::Reverse => -1,
                    _ => 0,
                };
                // context
                let gl = &genes[ri];
                let mut opposite = None;
                let mut best_ov = 0u64;
                let mut left: Option<(String, u64)> = None;
                let mut right: Option<(String, u64)> = None;
                let mut adj5 = None;
                let mut adj3 = None;
                for gn in gl {
                    let ov = gn.end.min(end).saturating_sub(gn.start.max(start));
                    if ov > 0 && ts != Strand::Unknown && gn.strand == ts.flip() && ov > best_ov {
                        best_ov = ov;
                        opposite = Some(gn.label.clone());
                    }
                    if gn.end <= start {
                        let d = start - gn.end;
                        if left.as_ref().is_none_or(|l| d < l.1) {
                            left = Some((gn.label.clone(), d));
                        }
                    }
                    if gn.start >= end {
                        let d = gn.start - end;
                        if right.as_ref().is_none_or(|r| d < r.1) {
                            right = Some((gn.label.clone(), d));
                        }
                    }
                    // touching a same-strand gene (within one bin)
                    let same = ts == Strand::Unknown || gn.strand == ts;
                    if same {
                        let touches_right = gn.start >= end.saturating_sub(BIN) && gn.start <= end + BIN; // gene starts after the region
                        let touches_left = gn.end + BIN >= start && gn.end <= start + BIN; // gene ends before the region
                        // + strand: gene after the region = region upstream (5'); - strand: the reverse
                        if touches_right {
                            if ts == Strand::Reverse { adj3 = Some(gn.label.clone()) } else { adj5 = Some(gn.label.clone()) }
                        }
                        if touches_left {
                            if ts == Strand::Reverse { adj5 = Some(gn.label.clone()) } else { adj3 = Some(gn.label.clone()) }
                        }
                    }
                }
                let antisense = best_ov * 2 >= end - start;
                let (class, adjacent) = if antisense {
                    ("antisense", None)
                } else if ts == Strand::Unknown && (adj5.is_some() || adj3.is_some()) {
                    ("between", adj5.or(adj3))
                } else if adj5.is_some() && adj3.is_some() {
                    ("between", adj5)
                } else if adj5.is_some() {
                    ("5utr", adj5)
                } else if adj3.is_some() {
                    ("3utr", adj3)
                } else if best_ov > 0 {
                    ("antisense", None)
                } else {
                    ("intergenic", None)
                };
                let mut overlaps: Vec<String> = Vec::new();
                for &fid in &rec.features {
                    let f = &g.features[fid as usize];
                    if f.kind == "source" || f.kind == "gene" || crate::bam::COUNTED_KINDS.contains(&f.kind.as_str()) {
                        continue;
                    }
                    if f.location.spans.iter().any(|sp| sp.start < end && sp.end > start) {
                        let label = format!("{} {}", f.kind, f.name);
                        if !overlaps.contains(&label) && overlaps.len() < 4 {
                            overlaps.push(label);
                        }
                    }
                }
                let longest_orf = if rec.sequence.is_empty() { 0 } else { longest_orf(&rec.sequence[start as usize..end as usize], ts, p.genetic_code) };
                regions.push(Region {
                    record: ri,
                    start,
                    end,
                    strand: strand_i8,
                    class,
                    depth,
                    peak,
                    by_condition,
                    opposite,
                    left,
                    right,
                    adjacent,
                    longest_orf,
                    overlaps,
                });
            }
        }
    }
    let total_found = regions.len();
    regions.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(std::cmp::Ordering::Equal));
    regions.truncate(p.limit);
    Ok(Result { regions, threshold, auto_threshold: auto, background, stranded, total_found })
}

/// Longest ORF (start codon to stop or region end) on the given strand, in amino acids.
fn longest_orf(s: &[u8], strand: Strand, table: u8) -> u32 {
    let rc;
    let seqs: Vec<&[u8]> = match strand {
        Strand::Forward => vec![s],
        Strand::Reverse => {
            rc = seq::reverse_complement(s);
            vec![&rc[..]]
        }
        _ => {
            rc = seq::reverse_complement(s);
            vec![s, &rc[..]]
        }
    };
    let mut best = 0u32;
    for q in seqs {
        for frame in 0..3 {
            let mut open: Option<u32> = None;
            let mut i = frame;
            let mut aa = 0u32;
            while i + 3 <= q.len() {
                let c = &q[i..i + 3];
                let a = seq::translate_codon(c, table);
                if a == b'*' {
                    if let Some(o) = open.take() {
                        best = best.max(aa - o);
                    }
                } else if open.is_none() && matches!(c, b"ATG" | b"GTG" | b"TTG") {
                    open = Some(aa);
                }
                aa += 1;
                i += 3;
            }
            if let Some(o) = open {
                best = best.max(aa - o);
            }
        }
    }
    best
}

fn median(v: &mut [f64]) -> f64 {
    quantile(v, 0.5)
}

fn quantile(v: &mut [f64], q: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    let k = ((v.len() - 1) as f64 * q).round() as usize;
    v.select_nth_unstable_by(k, |a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    v[k]
}

/// GFF3 lines for a set of regions.
pub fn gff3(g: &Genome, regions: &[Region]) -> String {
    let mut out = String::from("##gff-version 3\n");
    for (i, r) in regions.iter().enumerate() {
        let st = match r.strand {
            1 => '+',
            -1 => '-',
            _ => '.',
        };
        out.push_str(&format!(
            "{}\tGBX\ttranscribed_region\t{}\t{}\t{:.2}\t{}\t.\tID=gbx_tr_{:04};class={};mean_depth_per_million={:.2}{}\n",
            g.records[r.record].name,
            r.start + 1,
            r.end,
            r.depth,
            st,
            i + 1,
            r.class,
            r.depth,
            r.opposite.as_ref().map(|o| format!(";antisense_to={}", o)).unwrap_or_default()
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orf_lengths() {
        // ATG AAA AAA TAA → 3 aa before the stop
        assert_eq!(longest_orf(b"ATGAAAAAATAA", Strand::Forward, 11), 3);
        // reverse strand: reverse complement of the above
        assert_eq!(longest_orf(&seq::reverse_complement(b"ATGAAAAAATAA"), Strand::Reverse, 11), 3);
        assert_eq!(longest_orf(b"TAATAATAA", Strand::Forward, 11), 0);
    }
}
