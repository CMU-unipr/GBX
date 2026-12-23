//! Codon usage (RSCU, CAI, ENC, GC3) and open reading frames not in the annotation.

use serde::Serialize;

use crate::bam::{feature_label, CountModel};
use crate::model::Genome;
use crate::predict::{depth, rbs_for, Gene};
use crate::seq::{code, extract, reverse_complement};
use crate::transcripts::SampleCov;

const BASES: [u8; 4] = [b'T', b'C', b'A', b'G'];

fn codon_index(c: &[u8]) -> Option<usize> {
    let ix = |b: u8| BASES.iter().position(|&x| x == b);
    Some(ix(c[0])? * 16 + ix(c[1])? * 4 + ix(c[2])?)
}

fn codon_name(i: usize) -> String {
    [BASES[i / 16], BASES[(i / 4) % 4], BASES[i % 4]].iter().map(|&b| b as char).collect()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodonRow {
    pub codon: String,
    pub aa: char,
    pub count: u64,
    /// per thousand codons
    pub per_thousand: f64,
    /// relative synonymous codon usage: 1 = used as expected if all synonyms were equal
    pub rscu: f64,
    /// relative adaptiveness in the reference set (used for CAI)
    pub w: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneCodons {
    pub id: u32,
    pub label: String,
    pub product: String,
    pub record: usize,
    pub start: u64,
    pub end: u64,
    pub codons: u32,
    pub gc: f64,
    pub gc3: f64,
    pub cai: f64,
    pub enc: f64,
    /// in the reference set of highly expressed genes
    pub reference: bool,
    /// GC3 or CAI far from the genome (possible horizontal transfer)
    pub atypical: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodonUsage {
    pub table: u8,
    pub genes: Vec<GeneCodons>,
    pub codons: Vec<CodonRow>,
    /// "ribosomal proteins" or "all genes"
    pub reference_set: String,
    pub reference_count: usize,
    pub mean_gc3: f64,
    pub sd_gc3: f64,
    pub mean_cai: f64,
    pub sd_cai: f64,
    pub mean_enc: f64,
}

fn mean_sd(v: &[f64]) -> (f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0);
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    let s = (v.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (v.len().max(2) - 1) as f64).sqrt();
    (m, s)
}

/// Effective number of codons (Wright 1990) from codon counts of one gene.
fn enc(counts: &[u64; 64], aas: &[u8]) -> f64 {
    // group codons by amino acid
    let mut fam: std::collections::BTreeMap<u8, Vec<usize>> = Default::default();
    for (i, &a) in aas.iter().enumerate() {
        if a != b'*' {
            fam.entry(a).or_default().push(i);
        }
    }
    let mut by_k: std::collections::BTreeMap<usize, Vec<f64>> = Default::default();
    for idx in fam.values() {
        let k = idx.len();
        if k < 2 {
            continue;
        }
        let n: u64 = idx.iter().map(|&i| counts[i]).sum();
        if n < 2 {
            continue;
        }
        let s: f64 = idx.iter().map(|&i| (counts[i] as f64 / n as f64).powi(2)).sum();
        let f = (n as f64 * s - 1.0) / (n as f64 - 1.0);
        by_k.entry(k).or_default().push(f);
    }
    let fk = |k: usize| by_k.get(&k).filter(|v| !v.is_empty()).map(|v| v.iter().sum::<f64>() / v.len() as f64);
    let f2 = fk(2);
    let f4 = fk(4);
    let f3 = fk(3).or(match (f2, f4) {
        (Some(a), Some(b)) => Some((a + b) / 2.0),
        _ => None,
    });
    let f6 = fk(6);
    // number of amino acids in each degeneracy class of the code
    let nk = |k: usize| fam.values().filter(|v| v.len() == k).count() as f64;
    let mut e = fam.values().filter(|v| v.len() == 1).count() as f64;
    for (k, f) in [(2, f2), (3, f3), (4, f4), (6, f6)] {
        let n = nk(k);
        if n == 0.0 {
            continue;
        }
        match f {
            Some(f) if f > 0.0 => e += n / f,
            _ => e += n * k as f64, // no information: assume no bias
        }
    }
    e.clamp(20.0, 61.0)
}

pub fn codon_usage(g: &Genome, model: &CountModel, table: u8) -> CodonUsage {
    let aas = code(table).2.as_bytes();
    let mut genes = Vec::new();
    let mut per_gene: Vec<[u64; 64]> = Vec::new();
    for &fid in &model.features {
        let f = &g.features[fid as usize];
        if f.kind != "CDS" || f.is_pseudo() {
            continue;
        }
        let r = &g.records[f.record as usize];
        if r.sequence.is_empty() {
            continue;
        }
        let mut s = extract(&r.sequence, &f.location);
        let cs: usize = f.qualifier("codon_start").and_then(|x| x.parse().ok()).unwrap_or(1);
        if cs > 1 && s.len() > cs {
            s.drain(..cs - 1);
        }
        if s.len() < 90 {
            continue;
        }
        let mut c = [0u64; 64];
        let (mut gc, mut gc3, mut n3, mut nb) = (0u64, 0u64, 0u64, 0u64);
        for cod in s.chunks_exact(3) {
            if let Some(i) = codon_index(cod) {
                c[i] += 1;
                n3 += 1;
                if matches!(cod[2], b'G' | b'C') {
                    gc3 += 1;
                }
            }
            for &b in cod {
                if matches!(b, b'A' | b'C' | b'G' | b'T') {
                    nb += 1;
                    if matches!(b, b'G' | b'C') {
                        gc += 1;
                    }
                }
            }
        }
        // drop the final stop codon from the counts
        // (only when the last three bases are a codon in frame: partial genes may end anywhere)
        if s.len() % 3 == 0 {
            if let Some(i) = codon_index(&s[s.len() - 3..]) {
                if aas[i] == b'*' && c[i] > 0 {
                    c[i] -= 1;
                    n3 -= 1;
                }
            }
        }
        let product = f.qualifier("product").unwrap_or("").to_string();
        let lp = product.to_lowercase();
        let reference = lp.contains("ribosomal protein") && !lp.contains("transferase") && !lp.contains("modification") && !lp.contains("maturation");
        genes.push(GeneCodons {
            id: f.id,
            label: feature_label(f),
            product,
            record: f.record as usize,
            start: f.location.min_start(),
            end: f.location.max_end(),
            codons: n3 as u32,
            gc: gc as f64 / nb.max(1) as f64,
            gc3: gc3 as f64 / n3.max(1) as f64,
            cai: 0.0,
            enc: enc(&c, aas),
            reference,
            atypical: false,
        });
        per_gene.push(c);
    }
    // genome totals and reference set
    let mut total = [0u64; 64];
    for c in &per_gene {
        for i in 0..64 {
            total[i] += c[i];
        }
    }
    let nref = genes.iter().filter(|x| x.reference).count();
    let use_ribo = nref >= 10;
    if !use_ribo {
        for x in &mut genes {
            x.reference = false;
        }
    }
    let mut refc = [0u64; 64];
    for (k, c) in per_gene.iter().enumerate() {
        if !use_ribo || genes[k].reference {
            for i in 0..64 {
                refc[i] += c[i];
            }
        }
    }
    let synonyms = |i: usize| -> Vec<usize> { (0..64).filter(|&j| aas[j] == aas[i]).collect() };
    let rscu_of = |cnt: &[u64; 64], i: usize| -> f64 {
        let syn = synonyms(i);
        let sum: u64 = syn.iter().map(|&j| cnt[j]).sum();
        if sum == 0 { 0.0 } else { cnt[i] as f64 * syn.len() as f64 / sum as f64 }
    };
    let mut w = [0f64; 64];
    for i in 0..64 {
        let syn = synonyms(i);
        let maxr = syn.iter().map(|&j| rscu_of(&refc, j)).fold(0.0, f64::max);
        w[i] = if maxr > 0.0 { (rscu_of(&refc, i) / maxr).max(0.01) } else { 1.0 };
    }
    // CAI: geometric mean of w over informative codons (not Met, Trp, stops)
    for (k, c) in per_gene.iter().enumerate() {
        let (mut s, mut n) = (0f64, 0u64);
        for i in 0..64 {
            if aas[i] == b'*' || synonyms(i).len() < 2 || c[i] == 0 {
                continue;
            }
            s += c[i] as f64 * w[i].ln();
            n += c[i];
        }
        genes[k].cai = if n > 0 { (s / n as f64).exp() } else { 0.0 };
    }
    let (mgc3, sgc3) = mean_sd(&genes.iter().map(|x| x.gc3).collect::<Vec<_>>());
    let (mcai, scai) = mean_sd(&genes.iter().map(|x| x.cai).collect::<Vec<_>>());
    let (menc, _) = mean_sd(&genes.iter().map(|x| x.enc).collect::<Vec<_>>());
    for x in &mut genes {
        x.atypical = x.codons >= 100 && ((x.gc3 - mgc3).abs() > 2.0 * sgc3 || x.cai < mcai - 2.0 * scai);
    }
    let tot: u64 = total.iter().sum();
    let codons = (0..64)
        .map(|i| CodonRow {
            codon: codon_name(i),
            aa: aas[i] as char,
            count: total[i],
            per_thousand: total[i] as f64 * 1000.0 / tot.max(1) as f64,
            rscu: rscu_of(&total, i),
            w: w[i],
        })
        .collect();
    CodonUsage {
        table,
        genes,
        codons,
        reference_set: if use_ribo { "ribosomal proteins".into() } else { "all genes".into() },
        reference_count: if use_ribo { nref } else { per_gene.len() },
        mean_gc3: mgc3,
        sd_gc3: sgc3,
        mean_cai: mcai,
        sd_cai: scai,
        mean_enc: menc,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Orf {
    pub record: usize,
    pub start: u64,
    pub end: u64,
    pub strand: i8,
    pub frame: i8,
    pub length_aa: u32,
    pub start_codon: String,
    /// "intergenic", "antisense" (overlaps a gene on the other strand), "overlapping" (same strand, other frame)
    pub class: &'static str,
    pub overlaps: Option<String>,
    pub rbs: String,
    pub rbs_score: u8,
    pub gc3: f64,
    /// mean RNA-seq depth on the ORF strand, per million reads (None without stranded samples)
    pub depth: Option<f64>,
    /// mean log-likelihood ratio per codon, "codon usage of the annotated genes" vs "base composition only"
    pub coding_score: f64,
    /// share of annotated genes with a lower coding score (0–1): 0.5 = scores like a typical gene
    pub coding_percentile: f64,
    pub protein: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrfResult {
    pub orfs: Vec<Orf>,
    pub total: usize,
    /// probability that an annotated gene scores higher than an ORF hidden in another frame of a gene
    /// (0.5 = the score does not help, 1 = perfect separation)
    pub score_auc: Option<f64>,
    pub annotated_scored: usize,
}

/// Coding log-likelihood per codon: codon frequencies of annotated CDS vs the
/// frequencies expected from the genome's base composition (both strands).
fn coding_llr(g: &Genome, model: &CountModel, aas: &[u8]) -> [f64; 64] {
    let mut c = [1f64; 64];
    for &fid in &model.features {
        let f = &g.features[fid as usize];
        if f.kind != "CDS" || f.is_pseudo() || g.records[f.record as usize].sequence.is_empty() {
            continue;
        }
        let sq = extract(&g.records[f.record as usize].sequence, &f.location);
        if sq.len() % 3 != 0 || sq.len() < 90 {
            continue;
        }
        for k in (3..sq.len() - 3).step_by(3) {
            if let Some(i) = codon_index(&sq[k..k + 3]) {
                if aas[i] != b'*' {
                    c[i] += 1.0;
                }
            }
        }
    }
    let (mut at, mut gc) = (1f64, 1f64);
    for r in &g.records {
        for &b in &r.sequence {
            match b {
                b'A' | b'T' => at += 1.0,
                b'G' | b'C' => gc += 1.0,
                _ => {}
            }
        }
    }
    let p = |b: u8| if b == b'A' || b == b'T' { at / (at + gc) / 2.0 } else { gc / (at + gc) / 2.0 };
    // background over sense codons only, renormalised
    let mut bg = [0f64; 64];
    for i in 0..64 {
        if aas[i] != b'*' {
            bg[i] = p(BASES[i / 16]) * p(BASES[(i / 4) % 4]) * p(BASES[i % 4]);
        }
    }
    let bs: f64 = bg.iter().sum();
    let cs: f64 = (0..64).filter(|&i| aas[i] != b'*').map(|i| c[i]).sum();
    let mut out = [0f64; 64];
    for i in 0..64 {
        if aas[i] != b'*' {
            out[i] = ((c[i] / cs) / (bg[i] / bs)).ln();
        }
    }
    out
}

fn score_seq(s: &[u8], llr: &[f64; 64]) -> f64 {
    let (mut t, mut n) = (0.0, 0u32);
    for k in (3..s.len().saturating_sub(3)).step_by(3) {
        if let Some(i) = codon_index(&s[k..k + 3]) {
            t += llr[i];
            n += 1;
        }
    }
    if n > 0 { t / n as f64 } else { 0.0 }
}

/// Probability that a random positive scores above a random negative.
fn auc(pos: &[f64], neg: &[f64]) -> Option<f64> {
    if pos.len() < 5 || neg.len() < 5 {
        return None;
    }
    let mut all: Vec<(f64, bool)> = pos.iter().map(|&x| (x, true)).chain(neg.iter().map(|&x| (x, false))).collect();
    all.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let rank_sum: f64 = all.iter().enumerate().filter(|(_, x)| x.1).map(|(i, _)| (i + 1) as f64).sum();
    let (np, nn) = (pos.len() as f64, neg.len() as f64);
    Some((rank_sum - np * (np + 1.0) / 2.0) / (np * nn))
}

/// ORFs of at least `min_aa` codons (start ATG/GTG/TTG to stop) that do not end at the stop codon of an annotated CDS.
pub fn find_orfs(g: &Genome, model: &CountModel, table: u8, min_aa: u32, samples: &[SampleCov], limit: usize) -> OrfResult {
    let aas = code(table).2.as_bytes();
    let llr = coding_llr(g, model, aas);
    let mut annotated_scores: Vec<f64> = Vec::new();
    let mut shadow_scores: Vec<f64> = Vec::new();
    // stop positions of annotated CDS: (record, strand, forward coordinate of the stop end)
    let mut annotated = std::collections::HashSet::new();
    let mut genes: Vec<Gene> = Vec::new();
    for &fid in &model.features {
        let f = &g.features[fid as usize];
        let st = f.location.strand().as_i8();
        let (s, e) = (f.location.min_start(), f.location.max_end());
        if f.kind == "CDS" {
            annotated.insert((f.record as usize, st, if st >= 0 { e } else { s }));
        }
        genes.push(Gene { id: f.id, label: feature_label(f), record: f.record as usize, start: s, end: e, strand: st, kind: f.kind.clone() });
    }
    // other annotated CDS (gene features with children, pseudogenes) also count as annotated
    for f in &g.features {
        if f.kind == "CDS" || f.kind == "gene" {
            let st = f.location.strand().as_i8();
            let (s, e) = (f.location.min_start(), f.location.max_end());
            annotated.insert((f.record as usize, st, if st >= 0 { e } else { s }));
        }
    }
    let stranded = !samples.is_empty();
    let mut out = Vec::new();
    for (ri, r) in g.records.iter().enumerate() {
        let seq = &r.sequence;
        if seq.len() < 300 {
            continue;
        }
        let rc = reverse_complement(seq);
        let n = seq.len();
        for (strand, s) in [(1i8, &seq[..]), (-1i8, &rc[..])] {
            for frame in 0..3usize {
                let mut open: Option<usize> = None;
                let mut i = frame;
                while i + 3 <= n {
                    let c = &s[i..i + 3];
                    let a = codon_index(c).map(|x| aas[x]).unwrap_or(b'X');
                    if a == b'*' {
                        if let Some(o) = open.take() {
                            let len_aa = ((i - o) / 3) as u32;
                            if len_aa >= min_aa {
                                // forward coordinates, end includes the stop codon
                                let (fs, fe) = if strand > 0 { (o as u64, (i + 3) as u64) } else { ((n - i - 3) as u64, (n - o) as u64) };
                                let stop_end = if strand > 0 { fe } else { fs };
                                let sc = score_seq(&s[o..i + 3], &llr);
                                if !annotated.contains(&(ri, strand, stop_end)) {
                                    // ORFs mostly inside a gene (other frame or strand): the negatives for the AUC
                                    if genes.iter().any(|gn| gn.record == ri && (gn.end.min(fe).saturating_sub(gn.start.max(fs))) * 10 >= (fe - fs) * 8) {
                                        shadow_scores.push(sc);
                                    }
                                    out.push((ri, strand, frame, fs, fe, o, i, len_aa, sc));
                                } else {
                                    annotated_scores.push(sc);
                                }
                            }
                        }
                    } else if open.is_none() && matches!(c, b"ATG" | b"GTG" | b"TTG") {
                        open = Some(i);
                    }
                    i += 3;
                }
            }
        }
    }
    let total = out.len();
    out.sort_by(|a, b| b.8.partial_cmp(&a.8).unwrap_or(std::cmp::Ordering::Equal).then(b.7.cmp(&a.7)));
    out.truncate(limit);
    let mut sorted_ann = annotated_scores.clone();
    sorted_ann.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let pct = |x: f64| -> f64 {
        if sorted_ann.is_empty() {
            return 0.0;
        }
        sorted_ann.partition_point(|&v| v < x) as f64 / sorted_ann.len() as f64
    };
    let orfs = out
        .into_iter()
        .map(|(ri, strand, frame, fs, fe, o, i, len_aa, sc)| {
            let r = &g.records[ri];
            let s = if strand > 0 { r.sequence[fs as usize..fe as usize].to_vec() } else { reverse_complement(&r.sequence[fs as usize..fe as usize]) };
            let _ = (o, i);
            let gene = Gene { id: 0, label: String::new(), record: ri, start: fs, end: fe, strand, kind: "CDS".into() };
            let rb = rbs_for(&r.sequence, &gene, 0);
            let mut prot = String::with_capacity(len_aa as usize);
            let (mut gc3, mut n3) = (0u32, 0u32);
            for cod in s.chunks_exact(3).take(len_aa as usize) {
                prot.push(codon_index(cod).map(|x| aas[x] as char).unwrap_or('X'));
                n3 += 1;
                if matches!(cod[2], b'G' | b'C') {
                    gc3 += 1;
                }
            }
            // an alternative start codon is translated as methionine
            if !prot.is_empty() {
                prot.replace_range(0..1, "M");
            }
            // relation to annotated genes
            let mut class = "intergenic";
            let mut overlaps = None;
            for gn in genes.iter().filter(|x| x.record == ri && x.start < fe && x.end > fs) {
                if gn.strand == strand {
                    class = "overlapping";
                    overlaps = Some(gn.label.clone());
                    break;
                } else {
                    class = "antisense";
                    overlaps = Some(gn.label.clone());
                }
            }
            Orf {
                record: ri,
                start: fs,
                end: fe,
                strand,
                frame: if strand > 0 { (fs % 3) as i8 + 1 } else { -((frame as i8) + 1) },
                length_aa: len_aa,
                start_codon: String::from_utf8_lossy(&s[..3]).to_string(),
                class,
                overlaps,
                rbs: rb.site,
                rbs_score: rb.score,
                gc3: gc3 as f64 / n3.max(1) as f64,
                depth: if stranded { Some(depth(samples, ri, fs, fe, strand)) } else { None },
                coding_score: sc,
                coding_percentile: pct(sc),
                protein: prot,
            }
        })
        .collect();
    let score_auc = auc(&annotated_scores, &shadow_scores);
    OrfResult { orfs, total, score_auc, annotated_scored: annotated_scores.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enc_bounds() {
        let aas = code(11).2.as_bytes();
        // only one codon per amino acid used: strong bias, ENC near 20
        let mut c = [0u64; 64];
        for (i, &a) in aas.iter().enumerate() {
            if a != b'*' && !(0..i).any(|j| aas[j] == a) {
                c[i] = 50;
            }
        }
        assert!(enc(&c, aas) < 22.0);
        // all codons equally: no bias, ENC 61
        let mut u = [0u64; 64];
        for (i, &a) in aas.iter().enumerate() {
            if a != b'*' {
                u[i] = 50;
            }
        }
        assert!(enc(&u, aas) > 59.0);
    }
}
