//! Primer design for qPCR (and simple PCR), with specificity checked on the
//! whole open genome.
//!
//! Melting temperature: nearest-neighbour model with SantaLucia (1998)
//! unified parameters, monovalent-equivalent salt correction (Ahsen et al.
//! 2001: Na+ + 120·sqrt(Mg2+ − dNTP)), 50 nM oligo. Filters and scoring follow
//! common qPCR practice (Primer3-like defaults): 18–25 nt, Tm 58–62 °C,
//! GC 40–60 %, a G/C clamp, no long runs, limited self- and cross-
//! complementarity, amplicon 70–200 bp.

use serde::{Deserialize, Serialize};

use crate::model::Genome;
use crate::seq::reverse_complement;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PrimerSettings {
    pub min_len: usize,
    pub max_len: usize,
    pub opt_tm: f64,
    pub min_tm: f64,
    pub max_tm: f64,
    pub min_gc: f64,
    pub max_gc: f64,
    pub product_min: usize,
    pub product_max: usize,
    pub max_tm_diff: f64,
    /// mM
    pub na_mm: f64,
    pub mg_mm: f64,
    pub dntp_mm: f64,
    /// nM
    pub oligo_nm: f64,
    pub results: usize,
}

impl Default for PrimerSettings {
    fn default() -> Self {
        PrimerSettings {
            min_len: 18,
            max_len: 25,
            opt_tm: 60.0,
            min_tm: 58.0,
            max_tm: 62.0,
            min_gc: 40.0,
            max_gc: 60.0,
            product_min: 70,
            product_max: 200,
            max_tm_diff: 2.0,
            na_mm: 50.0,
            mg_mm: 1.5,
            dntp_mm: 0.6,
            oligo_nm: 50.0,
            results: 5,
        }
    }
}

/// (dH kcal/mol, dS cal/K/mol) for the 10 Watson-Crick nearest neighbours.
fn nn(a: u8, b: u8) -> Option<(f64, f64)> {
    Some(match (a, b) {
        (b'A', b'A') | (b'T', b'T') => (-7.9, -22.2),
        (b'A', b'T') => (-7.2, -20.4),
        (b'T', b'A') => (-7.2, -21.3),
        (b'C', b'A') | (b'T', b'G') => (-8.5, -22.7),
        (b'G', b'T') | (b'A', b'C') => (-8.4, -22.4),
        (b'C', b'T') | (b'A', b'G') => (-7.8, -21.0),
        (b'G', b'A') | (b'T', b'C') => (-8.2, -22.2),
        (b'C', b'G') => (-10.6, -27.2),
        (b'G', b'C') => (-9.8, -24.4),
        (b'G', b'G') | (b'C', b'C') => (-8.0, -19.9),
        _ => return None,
    })
}

/// Melting temperature (°C) of a perfectly matched duplex.
pub fn tm(seq: &[u8], s: &PrimerSettings) -> f64 {
    if seq.len() < 2 {
        return 0.0;
    }
    let mut dh = 0.0;
    let mut ds = 0.0;
    for w in seq.windows(2) {
        if let Some((h, e)) = nn(w[0].to_ascii_uppercase(), w[1].to_ascii_uppercase()) {
            dh += h;
            ds += e;
        }
    }
    for &end in [seq[0], seq[seq.len() - 1]].iter() {
        match end.to_ascii_uppercase() {
            b'G' | b'C' => {
                dh += 0.1;
                ds += -2.8;
            }
            _ => {
                dh += 2.3;
                ds += 4.1;
            }
        }
    }
    let free_mg = (s.mg_mm - s.dntp_mm).max(0.0);
    let na_eq = (s.na_mm + 120.0 * free_mg.sqrt()) / 1000.0; // M
    ds += 0.368 * (seq.len() as f64 - 1.0) * na_eq.ln();
    let ct = s.oligo_nm * 1e-9;
    let r = 1.9872;
    dh * 1000.0 / (ds + r * (ct / 4.0).ln()) - 273.15
}

pub fn gc_percent(seq: &[u8]) -> f64 {
    let gc = seq.iter().filter(|&&b| b == b'G' || b == b'C').count();
    100.0 * gc as f64 / seq.len().max(1) as f64
}

fn complementary(a: u8, b: u8) -> bool {
    matches!((a, b), (b'A', b'T') | (b'T', b'A') | (b'G', b'C') | (b'C', b'G'))
}

/// Longest run of complementary bases when `a` (5'→3') pairs antiparallel
/// with `b` (5'→3'), over every offset; and the longest run that includes
/// the 3' end of `a`.
pub fn complementarity(a: &[u8], b: &[u8]) -> (usize, usize) {
    let rb: Vec<u8> = b.iter().rev().copied().collect(); // b read 3'→5'
    let (n, m) = (a.len() as isize, rb.len() as isize);
    let mut best = 0;
    let mut best_end = 0;
    for off in -(m - 1)..n {
        let mut run = 0;
        for i in 0..n {
            let j = i - off;
            if j < 0 || j >= m {
                run = 0;
                continue;
            }
            if complementary(a[i as usize], rb[j as usize]) {
                run += 1;
                best = best.max(run);
                if i == n - 1 {
                    best_end = best_end.max(run);
                }
            } else {
                run = 0;
            }
        }
    }
    (best, best_end)
}

/// Longest stem of a hairpin (stem ≥ 3, loop ≥ 3) inside the primer.
pub fn hairpin(seq: &[u8]) -> usize {
    let n = seq.len();
    let mut best = 0;
    for i in 0..n {
        for j in (i + 4)..n {
            // stem pairs (i+t, j-t); the loop between them needs ≥ 3 bases
            let mut k = 0;
            while j >= i + 2 * k + 4 && complementary(seq[i + k], seq[j - k]) {
                k += 1;
            }
            best = best.max(k);
        }
    }
    best
}

fn max_run(seq: &[u8]) -> usize {
    let mut best = 1;
    let mut run = 1;
    for w in seq.windows(2) {
        if w[0] == w[1] {
            run += 1;
            best = best.max(run);
        } else {
            run = 1;
        }
    }
    best
}

fn max_dinucleotide_repeat(seq: &[u8]) -> usize {
    let mut best = 1;
    for start in 0..2 {
        let mut run = 1;
        let mut i = start;
        while i + 3 < seq.len() {
            if seq[i] == seq[i + 2] && seq[i + 1] == seq[i + 3] && seq[i] != seq[i + 1] {
                run += 1;
                best = best.max(run);
            } else {
                run = 1;
            }
            i += 2;
        }
    }
    best
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Primer {
    pub seq: String,
    /// 0-based start and end on the record (forward coordinates)
    pub start: u64,
    pub end: u64,
    /// 1 = forward (left) primer, -1 = reverse (right) primer
    pub strand: i8,
    pub tm: f64,
    pub gc: f64,
    pub self_any: usize,
    pub self_end: usize,
    pub hairpin: usize,
    /// binding sites on the genome (3' 12 nt exact, ≤ 3 mismatches overall)
    pub sites: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimerPair {
    pub left: Primer,
    pub right: Primer,
    pub product: usize,
    pub product_tm: f64,
    pub pair_any: usize,
    pub pair_end: usize,
    /// predicted amplicons on the genome (1 = specific)
    pub amplicons: usize,
    pub penalty: f64,
    pub warnings: Vec<String>,
}

struct Cand {
    p: Primer,
    pen: f64,
}

fn evaluate(seq: &[u8], start: u64, strand: i8, s: &PrimerSettings) -> Option<Cand> {
    if seq.iter().any(|b| !matches!(b, b'A' | b'C' | b'G' | b'T')) {
        return None;
    }
    let t = tm(seq, s);
    if t < s.min_tm || t > s.max_tm {
        return None;
    }
    let gc = gc_percent(seq);
    if gc < s.min_gc || gc > s.max_gc {
        return None;
    }
    // G/C clamp: 1–3 G or C among the last five bases, and not 4–5
    let last5 = &seq[seq.len() - 5..];
    let clamp = last5.iter().filter(|&&b| b == b'G' || b == b'C').count();
    if clamp == 0 || clamp > 3 {
        return None;
    }
    if max_run(seq) > 4 || max_dinucleotide_repeat(seq) > 4 {
        return None;
    }
    let (self_any, self_end) = complementarity(seq, seq);
    if self_any > 8 || self_end > 3 {
        return None;
    }
    let hp = hairpin(seq);
    if hp > 4 {
        return None;
    }
    let pen = (t - s.opt_tm).abs() + (gc - 50.0).abs() / 10.0 + self_any as f64 * 0.2 + self_end as f64 * 0.5 + hp as f64 * 0.3
        + (seq.len() as f64 - 20.0).abs() * 0.1;
    Some(Cand {
        p: Primer {
            seq: String::from_utf8_lossy(seq).into_owned(),
            start,
            end: start + seq.len() as u64,
            strand,
            tm: (t * 10.0).round() / 10.0,
            gc: (gc * 10.0).round() / 10.0,
            self_any,
            self_end,
            hairpin: hp,
            sites: 0,
        },
        pen,
    })
}

/// Index of 12-mers of the whole genome (forward strand), for specificity.
pub struct KmerIndex {
    /// (kmer << 40) | global position
    entries: Vec<u64>,
    /// start of each record in global coordinates
    offsets: Vec<u64>,
}

const K: usize = 12;

fn encode(s: &[u8]) -> Option<u64> {
    let mut v = 0u64;
    for &b in s {
        v = (v << 2)
            | match b {
                b'A' => 0,
                b'C' => 1,
                b'G' => 2,
                b'T' => 3,
                _ => return None,
            };
    }
    Some(v)
}

impl KmerIndex {
    pub fn build(g: &Genome) -> KmerIndex {
        let mut entries = Vec::new();
        let mut offsets = Vec::new();
        let mut off = 0u64;
        for r in &g.records {
            offsets.push(off);
            let s = &r.sequence;
            if s.len() >= K {
                for i in 0..=s.len() - K {
                    if let Some(k) = encode(&s[i..i + K]) {
                        entries.push((k << 40) | (off + i as u64));
                    }
                }
            }
            off += r.sequence.len() as u64 + 1;
        }
        entries.sort_unstable();
        KmerIndex { entries, offsets }
    }

    fn lookup(&self, kmer: u64) -> &[u64] {
        let lo = self.entries.partition_point(|&e| (e >> 40) < kmer);
        let hi = self.entries.partition_point(|&e| (e >> 40) <= kmer);
        &self.entries[lo..hi]
    }

    fn locate(&self, global: u64) -> (usize, u64) {
        let r = self.offsets.partition_point(|&o| o <= global) - 1;
        (r, global - self.offsets[r])
    }

    /// Binding sites of a primer: (record, 0-based position of the site's
    /// leftmost base, strand of the primer's sequence on the genome).
    /// The 3' 12 nt must match exactly; at most 3 mismatches overall.
    pub fn sites(&self, g: &Genome, primer: &[u8]) -> Vec<(usize, u64, i8)> {
        let n = primer.len();
        if n < K {
            return Vec::new();
        }
        let mut out = Vec::new();
        // primer read on the forward strand: its 3' end is its last K bases
        if let Some(k) = encode(&primer[n - K..]) {
            for &e in self.lookup(k) {
                let (r, pos) = self.locate(e & ((1 << 40) - 1));
                let start = pos as i64 - (n - K) as i64;
                if start < 0 {
                    continue;
                }
                let seq = &g.records[r].sequence;
                let site = &seq[start as usize..(start as usize + n).min(seq.len())];
                if site.len() == n && site.iter().zip(primer).filter(|(a, b)| a != b).count() <= 3 {
                    out.push((r, start as u64, 1));
                }
            }
        }
        // primer binding the reverse strand: its reverse complement appears on
        // the forward strand, with the primer's 3' end at the left
        let rc = reverse_complement(primer);
        if let Some(k) = encode(&rc[..K]) {
            for &e in self.lookup(k) {
                let (r, pos) = self.locate(e & ((1 << 40) - 1));
                let seq = &g.records[r].sequence;
                let end = pos as usize + n;
                if end > seq.len() {
                    continue;
                }
                let site = &seq[pos as usize..end];
                if site.iter().zip(&rc).filter(|(a, b)| a != b).count() <= 3 {
                    out.push((r, pos, -1));
                }
            }
        }
        out
    }
}

/// Design primer pairs whose amplicon lies inside [start, end) of `record`.
pub fn design(g: &Genome, index: Option<&KmerIndex>, record: usize, start: u64, end: u64, s: &PrimerSettings) -> Result<Vec<PrimerPair>, String> {
    let seq = &g.records.get(record).ok_or("no such record")?.sequence;
    if seq.is_empty() {
        return Err("questa sequenza non contiene basi nel file".into());
    }
    let end = end.min(seq.len() as u64);
    if end <= start || (end - start) < s.product_min as u64 {
        return Err(format!("la regione è più corta dell'amplicone minimo ({} bp)", s.product_min));
    }
    let (a, b) = (start as usize, end as usize);
    let mut lefts = Vec::new();
    let mut rights = Vec::new();
    for i in a..b {
        for len in s.min_len..=s.max_len {
            if i + len > b {
                break;
            }
            let w = &seq[i..i + len];
            if let Some(c) = evaluate(w, i as u64, 1, s) {
                lefts.push(c);
            }
            let rc = reverse_complement(w);
            if let Some(c) = evaluate(&rc, i as u64, -1, s) {
                rights.push(c);
            }
        }
    }
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (li, l) in lefts.iter().enumerate() {
        for (ri, r) in rights.iter().enumerate() {
            if r.p.start < l.p.end {
                continue;
            }
            let product = (r.p.end - l.p.start) as usize;
            if product < s.product_min || product > s.product_max {
                continue;
            }
            let dt = (l.p.tm - r.p.tm).abs();
            if dt > s.max_tm_diff {
                continue;
            }
            let pen = l.pen + r.pen + dt + (product as f64 - 110.0).abs() / 60.0;
            pairs.push((pen, li, ri));
        }
    }
    pairs.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap());
    let mut out: Vec<PrimerPair> = Vec::new();
    for (pen, li, ri) in pairs.into_iter().take(400) {
        let (l, r) = (&lefts[li].p, &rights[ri].p);
        // keep the results diverse: no two pairs sharing a primer position
        if out.iter().any(|p| p.left.start.abs_diff(l.start) < 4 || p.right.end.abs_diff(r.end) < 4) {
            continue;
        }
        let (pair_any, pair_end) = {
            let (a1, e1) = complementarity(l.seq.as_bytes(), r.seq.as_bytes());
            let (_, e2) = complementarity(r.seq.as_bytes(), l.seq.as_bytes());
            (a1, e1.max(e2))
        };
        if pair_any > 8 || pair_end > 3 {
            continue;
        }
        let mut left = l.clone();
        let mut right = r.clone();
        let mut amplicons = 1;
        let mut warnings = Vec::new();
        if let Some(ix) = index {
            let ls = ix.sites(g, left.seq.as_bytes());
            let rs = ix.sites(g, right.seq.as_bytes());
            left.sites = ls.len();
            right.sites = rs.len();
            // products: a primer site on + followed, within 3 kb, by a site on −
            let all: Vec<(usize, u64, i8, u64)> = ls
                .iter()
                .map(|&(rec, p, st)| (rec, p, st, left.seq.len() as u64))
                .chain(rs.iter().map(|&(rec, p, st)| (rec, p, st, right.seq.len() as u64)))
                .collect();
            amplicons = 0;
            for &(r1, p1, s1, _) in all.iter().filter(|x| x.2 == 1) {
                for &(r2, p2, s2, n2) in all.iter().filter(|x| x.2 == -1) {
                    if r1 == r2 && s1 == 1 && s2 == -1 && p2 + n2 > p1 && p2 + n2 - p1 <= 3000 {
                        amplicons += 1;
                    }
                }
            }
            if left.sites > 1 || right.sites > 1 {
                warnings.push("un primer si lega anche altrove nel genoma".into());
            }
            if amplicons > 1 {
                warnings.push(format!("{} ampliconi previsti nel genoma", amplicons));
            }
        } else {
            warnings.push("specificità non controllata (genoma troppo grande)".into());
        }
        let amp = &seq[left.start as usize..right.end as usize];
        let product_tm = 81.5 + 16.6 * (s.na_mm / 1000.0).log10() + 0.41 * gc_percent(amp) - 600.0 / amp.len() as f64;
        out.push(PrimerPair {
            product: amp.len(),
            product_tm: (product_tm * 10.0).round() / 10.0,
            pair_any,
            pair_end,
            amplicons,
            penalty: (pen * 100.0).round() / 100.0 + if amplicons > 1 { 10.0 } else { 0.0 },
            warnings,
            left,
            right,
        });
        if out.len() >= s.results * 3 {
            break;
        }
    }
    out.sort_by(|a, b| a.penalty.partial_cmp(&b.penalty).unwrap());
    out.truncate(s.results);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tm_is_plausible() {
        let s = PrimerSettings::default();
        // a 20-mer with 50% GC melts around 55–62 °C under qPCR conditions
        let t = tm(b"AGCGGATAACAATTTCACAC", &s);
        assert!(t > 50.0 && t < 62.0, "{}", t);
        // longer and GC-richer melts higher
        assert!(tm(b"GCGGCGCCGCAGCGGCGCGC", &s) > tm(b"ATATTATAATATTTATATAA", &s) + 20.0);
        assert!(tm(b"AGCGGATAACAATTTCACACAGGA", &s) > t);
    }

    #[test]
    fn complementarity_and_hairpin() {
        // perfectly self-complementary palindrome
        let (any, end) = complementarity(b"GAATTC", b"GAATTC");
        assert_eq!(any, 6);
        assert_eq!(end, 6);
        assert_eq!(complementarity(b"AAAAAA", b"AAAAAA").0, 0);
        assert!(hairpin(b"GGGGCAAAAGCCCC") >= 4);
        assert!(hairpin(b"ACACACACACACAC") < 3);
    }
}
