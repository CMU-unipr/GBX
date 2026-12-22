//! Primer design for qPCR and PCR, and evaluation of existing primers.
//!
//! Melting temperature: nearest-neighbour model with SantaLucia (1998)
//! unified parameters, monovalent-equivalent salt correction (Ahsen et al.
//! 2001: Na+ + 120·sqrt(Mg2+ − dNTP)). Hairpins and dimers: see `thermo`.
//! Specificity: every position of the open genome is compared with each
//! primer on both strands, with no seed, and all the products that the two
//! primers could give are listed (the criteria of Primer-BLAST: a site is safe
//! with 6 or more mismatches, or with 2 or more in the last five bases).

use serde::{Deserialize, Serialize};

use crate::model::Genome;
use crate::seq::reverse_complement;
use crate::thermo::{self, Structure};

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
    /// highest melting temperature allowed for hairpins and dimers (°C)
    pub max_structure_tm: f64,
    /// one to three G or C among the last five bases
    pub gc_clamp: bool,
    /// longest run of one base
    pub max_run: usize,
    /// 0: product inside the region; > 0: the product contains the whole
    /// region, with the primers within this many bases outside it
    pub flank: usize,
    /// also pick a hydrolysis (TaqMan) probe
    pub probe: bool,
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
            max_structure_tm: 47.0,
            gc_clamp: true,
            max_run: 4,
            flank: 0,
            probe: false,
        }
    }
}

/// (dH kcal/mol, dS cal/K/mol) for the 10 Watson-Crick nearest neighbours.
pub fn nn(a: u8, b: u8) -> Option<(f64, f64)> {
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

/// A place of the genome where a primer could bind.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Site {
    pub record: usize,
    /// 0-based leftmost base
    pub start: u64,
    /// 1: the primer reads like the + strand (extends to the right)
    pub strand: i8,
    pub mismatches: u32,
    /// mismatches among the last five bases (3' end)
    pub mismatches3: u32,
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
    pub hairpin: Structure,
    pub self_dimer: Structure,
    /// binding sites on the genome with up to 3 mismatches
    pub sites: usize,
    pub notes: Vec<String>,
}

/// A product that the pair could amplify.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Product {
    pub record: usize,
    pub start: u64,
    pub end: u64,
    pub size: u64,
    /// primers on the left and on the right end ("F" or "R")
    pub ends: (char, char),
    pub mismatches: (u32, u32),
    /// gene at that position
    pub gene: String,
    pub intended: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrimerPair {
    pub left: Primer,
    pub right: Primer,
    pub probe: Option<Primer>,
    pub product: usize,
    pub product_tm: f64,
    pub product_gc: f64,
    pub dimer: Structure,
    /// suggested first annealing temperature (Taq): lower Tm − 3 °C
    pub annealing: f64,
    /// calculated optimum (Rychlik et al. 1990)
    pub annealing_opt: f64,
    /// predicted products on the genome (1 = specific)
    pub amplicons: usize,
    pub products: Vec<Product>,
    pub penalty: f64,
    pub warnings: Vec<String>,
    /// sequence of the expected product
    pub amplicon: String,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Tm, GC and simple composition rules; the structures are computed later.
fn passes(seq: &[u8], s: &PrimerSettings) -> Option<(f64, f64)> {
    if seq.iter().any(|b| !matches!(b, b'A' | b'C' | b'G' | b'T')) {
        return None;
    }
    let gc = gc_percent(seq);
    if gc < s.min_gc || gc > s.max_gc || max_run(seq) > s.max_run || max_dinucleotide_repeat(seq) > 4 {
        return None;
    }
    if s.gc_clamp {
        let clamp = seq[seq.len() - 5..].iter().filter(|&&b| b == b'G' || b == b'C').count();
        if clamp == 0 || clamp > 3 {
            return None;
        }
    }
    let t = tm(seq, s);
    if t < s.min_tm || t > s.max_tm {
        return None;
    }
    let pen = (t - s.opt_tm).abs() + (gc - 50.0).abs() / 10.0 + (seq.len() as f64 - 20.0).abs() * 0.1;
    Some((t, pen))
}

/// Everything that can be said about one oligo without the genome.
pub fn describe(seq: &[u8], start: u64, strand: i8, s: &PrimerSettings) -> Primer {
    let mut notes = Vec::new();
    let (t, gc) = (tm(seq, s), gc_percent(seq));
    let (hairpin, self_dimer) = (thermo::hairpin(seq, s), thermo::dimer(seq, seq, s));
    if t < s.min_tm - 0.05 || t > s.max_tm + 0.05 {
        notes.push(format!("Tm {:.1} °C is outside {:.0}–{:.0} °C", t, s.min_tm, s.max_tm));
    }
    if gc < s.min_gc || gc > s.max_gc {
        notes.push(format!("GC {:.0}% is outside {:.0}–{:.0}%", gc, s.min_gc, s.max_gc));
    }
    if seq.len() < s.min_len || seq.len() > s.max_len {
        notes.push(format!("length {} nt is outside {}–{} nt", seq.len(), s.min_len, s.max_len));
    }
    if max_run(seq) > s.max_run {
        notes.push(format!("a base is repeated {} times in a row", max_run(seq)));
    }
    if seq.len() >= 5 {
        let clamp = seq[seq.len() - 5..].iter().filter(|&&b| b == b'G' || b == b'C').count();
        if s.gc_clamp && clamp == 0 {
            notes.push("no G or C among the last five bases: weak 3′ end".into());
        } else if s.gc_clamp && clamp > 3 {
            notes.push(format!("{clamp} G or C among the last five bases: the 3′ end can stick to wrong sites"));
        }
    }
    structure_note(&mut notes, "hairpin", &hairpin, s);
    structure_note(&mut notes, "self-dimer", &self_dimer, s);
    Primer { seq: String::from_utf8_lossy(seq).into_owned(), start, end: start + seq.len() as u64, strand, tm: round1(t), gc: round1(gc), hairpin, self_dimer, sites: 0, notes }
}

fn structure_note(notes: &mut Vec<String>, what: &str, x: &Structure, s: &PrimerSettings) {
    if let Some(t) = x.tm {
        if t > s.max_structure_tm || (what != "hairpin" && x.dg < -9.0) {
            notes.push(format!("stable {what} (ΔG {:.1} kcal/mol, Tm {:.0} °C{})", x.dg, t, if x.end3 { ", at the 3′ end" } else { "" }));
        }
    }
}

/// Places where each primer could bind: at most 5 mismatches, and at most 1
/// in the last five bases. Every position is examined (primers up to 32 nt;
/// of longer ones, the last 32).
pub fn find_sites(g: &Genome, primers: &[&[u8]]) -> Vec<Vec<Site>> {
    const LOW: u64 = 0x5555_5555_5555_5555;
    let code = |b: u8| match b {
        b'A' => Some(0u64),
        b'C' => Some(1),
        b'G' => Some(2),
        b'T' => Some(3),
        _ => None,
    };
    let pack = |s: &[u8]| s.iter().fold(0u64, |v, &b| (v << 2) | code(b).unwrap_or(0));
    struct Q {
        n: usize,
        extra: usize,
        fwd: u64,
        rev: u64,
        mask: u64,
        end_rev: u64,
    }
    let qs: Vec<Q> = primers
        .iter()
        .map(|p| {
            let n = p.len().min(32);
            let core = &p[p.len() - n..];
            Q {
                n,
                extra: p.len() - n,
                fwd: pack(core),
                rev: pack(&reverse_complement(core)),
                mask: if n == 32 { u64::MAX } else { (1u64 << (2 * n)) - 1 },
                // read on the other strand, the 3' end is the first five bases
                end_rev: 0x3FFu64 << (2 * n.saturating_sub(5)),
            }
        })
        .collect();
    let mut out: Vec<Vec<Site>> = vec![Vec::new(); primers.len()];
    for (record, r) in g.records.iter().enumerate() {
        let (mut w, mut good) = (0u64, 0usize);
        let len = r.sequence.len();
        for (i, &b) in r.sequence.iter().enumerate() {
            match code(b) {
                Some(c) => {
                    w = (w << 2) | c;
                    good += 1;
                }
                None => {
                    w <<= 2;
                    good = 0;
                }
            }
            for (q, out) in qs.iter().zip(out.iter_mut()) {
                if good < q.n {
                    continue;
                }
                for (target, end, strand) in [(q.fwd, 0x3FFu64, 1i8), (q.rev, q.end_rev, -1)] {
                    let x = (w ^ target) & q.mask;
                    let d = (x | (x >> 1)) & LOW;
                    let mm = d.count_ones();
                    if mm <= 5 {
                        let m3 = (d & end).count_ones();
                        let start = if strand == 1 { (i + 1).checked_sub(q.n + q.extra) } else { Some(i + 1 - q.n) };
                        if let Some(start) = start {
                            if m3 <= 1 && start + q.n + q.extra <= len {
                                out.push(Site { record, start: start as u64, strand, mismatches: mm, mismatches3: m3 });
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

/// Name of the gene that overlaps a region most.
fn gene_at(g: &Genome, record: usize, start: u64, end: u64) -> String {
    g.features
        .iter()
        .filter(|f| f.record as usize == record && f.kind != "source" && f.kind != "region")
        .filter_map(|f| {
            let (a, b) = (f.location.min_start().max(start), f.location.max_end().min(end));
            (b > a).then(|| (b - a, f.qualifier("locus_tag").is_some(), f))
        })
        .max_by_key(|x| (x.0, x.1))
        .map(|(_, _, f)| {
            let tag = f.qualifier("locus_tag").unwrap_or("");
            let gene = f.qualifier("gene").unwrap_or("");
            match (tag, gene) {
                ("", "") => f.name.clone(),
                ("", n) | (n, "") => n.to_string(),
                (t, n) => format!("{t} {n}"),
            }
        })
        .unwrap_or_default()
}

/// Products between any two sites of the two primers, up to `max` bases.
fn products(g: &Genome, left: &Primer, right: &Primer, ls: &[Site], rs: &[Site], max: u64, intended: Option<(usize, u64, u64)>) -> Vec<Product> {
    let all = || ls.iter().map(|s| (s, 'F', left.seq.len() as u64)).chain(rs.iter().map(|s| (s, 'R', right.seq.len() as u64)));
    let mut minus: Vec<_> = all().filter(|x| x.0.strand == -1).map(|x| (x.0.record, x.0.start + x.2, x)).collect();
    minus.sort_by_key(|x| (x.0, x.1));
    let mut out = Vec::new();
    for (a, na, la) in all().filter(|x| x.0.strand == 1) {
        let from = minus.partition_point(|x| (x.0, x.1) < (a.record, a.start + la));
        for &(rec, end, (b, nb, lb)) in &minus[from..] {
            if rec != a.record || end - a.start > max {
                break;
            }
            if b.start < a.start || end - a.start < la.max(lb) {
                continue;
            }
            out.push(Product {
                record: rec,
                start: a.start,
                end,
                size: end - a.start,
                ends: (na, nb),
                mismatches: (a.mismatches, b.mismatches),
                gene: String::new(),
                intended: intended == Some((rec, a.start, end)),
            });
        }
    }
    out.sort_by_key(|p| (!p.intended, p.mismatches.0 + p.mismatches.1, p.record, p.start));
    for p in out.iter_mut().take(20) {
        p.gene = gene_at(g, p.record, p.start, p.end);
    }
    out
}

/// Complete a pair: dimer, annealing temperature, sites and products.
fn finish(g: &Genome, record: usize, mut left: Primer, mut right: Primer, dimer: Structure, s: &PrimerSettings, pen: f64) -> PrimerPair {
    let sites = find_sites(g, &[left.seq.as_bytes(), right.seq.as_bytes()]);
    let near = |v: &[Site]| v.iter().filter(|x| x.mismatches <= 3).count();
    left.sites = near(&sites[0]);
    right.sites = near(&sites[1]);
    let seq = &g.records[record].sequence;
    let amp = &seq[left.start as usize..right.end as usize];
    let gc = gc_percent(amp);
    let product_tm = 81.5 + 16.6 * (s.na_mm / 1000.0).log10() + 0.41 * gc - 600.0 / amp.len() as f64;
    let max = (2 * s.product_max as u64).max(3000);
    let products = products(g, &left, &right, &sites[0], &sites[1], max, Some((record, left.start, right.end)));
    let amplicons = products.len();
    let mut warnings = Vec::new();
    for (n, p) in [("Forward", &left), ("Reverse", &right)] {
        warnings.extend(p.notes.iter().map(|x| format!("{n}: {x}")));
    }
    structure_note(&mut warnings, "dimer between the two primers", &dimer, s);
    if amplicons > 1 {
        warnings.push(format!("{amplicons} products are possible on the genome"));
    }
    let low = left.tm.min(right.tm);
    PrimerPair {
        product: amp.len(),
        product_tm: round1(product_tm),
        product_gc: round1(gc),
        annealing: (low - 3.0).round(),
        annealing_opt: round1(0.3 * low + 0.7 * product_tm - 14.9),
        amplicon: String::from_utf8_lossy(amp).into_owned(),
        probe: None,
        dimer,
        amplicons,
        products,
        penalty: (pen * 100.0).round() / 100.0 + if amplicons > 1 { 10.0 } else { 0.0 },
        warnings,
        left,
        right,
    }
}

/// Hydrolysis probe between the primers: Tm 7–11 °C above them, no G at the
/// 5' end, no run of four G, more C than G.
fn pick_probe(g: &Genome, record: usize, p: &PrimerPair, s: &PrimerSettings) -> Option<Primer> {
    let seq = &g.records[record].sequence;
    let (a, b) = (p.left.end as usize + 1, (p.right.start as usize).saturating_sub(1));
    let base = (p.left.tm + p.right.tm) / 2.0;
    let mut v = Vec::new();
    for i in a..b {
        for len in 20..=30 {
            if i + len > b {
                break;
            }
            for strand in [1i8, -1] {
                let w = if strand == 1 { seq[i..i + len].to_vec() } else { reverse_complement(&seq[i..i + len]) };
                let count = |c: u8| w.iter().filter(|&&x| x == c).count();
                if w.iter().any(|b| !matches!(b, b'A' | b'C' | b'G' | b'T')) || w[0] == b'G' || count(b'G') > count(b'C') || max_run(&w) > 4 || w.windows(4).any(|x| x == b"GGGG") {
                    continue;
                }
                let (t, gc) = (tm(&w, s), gc_percent(&w));
                if !(base + 7.0..=base + 11.0).contains(&t) || !(30.0..=70.0).contains(&gc) {
                    continue;
                }
                v.push(((t - base - 9.0).abs() + (len as f64 - 24.0).abs() * 0.1, i, strand, w));
            }
        }
    }
    v.sort_by(|x, y| x.0.total_cmp(&y.0));
    v.into_iter().take(40).find_map(|(_, i, strand, w)| {
        let mut wide = s.clone();
        wide.min_tm = 0.0;
        wide.max_tm = 200.0;
        wide.min_gc = 0.0;
        wide.max_gc = 100.0;
        wide.max_len = 40;
        wide.gc_clamp = false;
        let d = describe(&w, i as u64, strand, &wide);
        let free = |x: &[u8]| thermo::dimer(&w, x, s).tm.is_none_or(|t| t <= s.max_structure_tm);
        (d.notes.is_empty() && free(p.left.seq.as_bytes()) && free(p.right.seq.as_bytes())).then_some(d)
    })
}

/// Design primer pairs for [start, end) of `record`: the product lies inside
/// it or, with `flank` > 0, contains all of it.
pub fn design(g: &Genome, record: usize, start: u64, end: u64, s: &PrimerSettings) -> Result<Vec<PrimerPair>, String> {
    let seq = &g.records.get(record).ok_or("no such record")?.sequence;
    if seq.is_empty() {
        return Err("this sequence has no bases in the file".into());
    }
    if s.min_len < 15 || s.max_len > 36 || s.min_len > s.max_len || s.product_min > s.product_max || s.min_tm > s.max_tm {
        return Err("check the criteria: primers of 15–36 nt, and each minimum below its maximum".into());
    }
    let end = end.min(seq.len() as u64);
    let whole = s.flank > 0;
    if end <= start || (!whole && (end - start) < s.product_min as u64) {
        return Err(format!("the region is shorter than the minimum product ({} bp)", s.product_min));
    }
    let (a, b) = (start as usize, end as usize);
    // windows allowed for the two primers, and the sizes of the product
    let (lw, rw, pmin, pmax) = if whole {
        (a.saturating_sub(s.flank)..a, b..(b + s.flank).min(seq.len()), b - a, b - a + 2 * s.flank)
    } else {
        (a..b, a..b, s.product_min, s.product_max)
    };
    struct Cand {
        start: usize,
        end: usize,
        tm: f64,
        pen: f64,
        seq: Vec<u8>,
    }
    let scan = |range: std::ops::Range<usize>, rev: bool| {
        let mut v = Vec::new();
        for i in range.clone() {
            for len in s.min_len..=s.max_len {
                if i + len > range.end {
                    break;
                }
                let w = if rev { reverse_complement(&seq[i..i + len]) } else { seq[i..i + len].to_vec() };
                if let Some((tm, pen)) = passes(&w, s) {
                    v.push(Cand { start: i, end: i + len, tm, pen, seq: w });
                }
            }
        }
        v
    };
    let (lefts, rights) = (scan(lw, false), scan(rw, true));
    let ideal = if whole { (b - a) as f64 } else { (110.0f64).clamp(pmin as f64, pmax as f64) };
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (li, l) in lefts.iter().enumerate() {
        let from = rights.partition_point(|r| r.start < l.end);
        for (ri, r) in rights.iter().enumerate().skip(from) {
            let product = r.end - l.start;
            if product > pmax + s.max_len {
                break;
            }
            let dt = (l.tm - r.tm).abs();
            if product < pmin || product > pmax || dt > s.max_tm_diff {
                continue;
            }
            let size = if whole { (product as f64 - ideal) / (2.0 * s.flank as f64) } else { (product as f64 - ideal).abs() / 60.0 };
            pairs.push((l.pen + r.pen + dt + size, li, ri));
        }
    }
    pairs.sort_by(|x, y| x.0.total_cmp(&y.0));
    // structures are computed only for the primers that are considered
    let mut known: std::collections::HashMap<(bool, usize), Option<Primer>> = std::collections::HashMap::new();
    let mut oligo = |rev: bool, k: usize| {
        known
            .entry((rev, k))
            .or_insert_with(|| {
                let c = if rev { &rights[k] } else { &lefts[k] };
                let p = describe(&c.seq, c.start as u64, if rev { -1 } else { 1 }, s);
                p.notes.is_empty().then_some(p)
            })
            .clone()
    };
    let mut out: Vec<PrimerPair> = Vec::new();
    let (mut checked, mut specific) = (0, 0);
    for (pen, li, ri) in pairs {
        let (l, r) = (&lefts[li], &rights[ri]);
        // keep the results diverse: no two pairs sharing a primer position
        if out.iter().any(|p| p.left.start.abs_diff(l.start as u64) < 4 || p.right.end.abs_diff(r.end as u64) < 4) {
            continue;
        }
        let (Some(left), Some(right)) = (oligo(false, li), oligo(true, ri)) else { continue };
        checked += 1;
        if checked > 400 {
            break;
        }
        let dimer = thermo::dimer(&l.seq, &r.seq, s);
        if dimer.tm.is_some_and(|t| t > s.max_structure_tm) || dimer.dg < -9.0 {
            continue;
        }
        let load = |x: &Structure| x.tm.map_or(0.0, |t| (t - 20.0).max(0.0) / 20.0);
        let pen = pen + load(&left.hairpin) + load(&left.self_dimer) + load(&right.hairpin) + load(&right.self_dimer) + load(&dimer);
        let mut pair = finish(g, record, left, right, dimer, s, pen);
        if s.probe {
            pair.probe = pick_probe(g, record, &pair, s).map(|mut x| {
                x.sites = find_sites(g, &[x.seq.as_bytes()])[0].iter().filter(|v| v.mismatches <= 3).count();
                x
            });
            if pair.probe.is_none() {
                continue;
            }
        }
        specific += (pair.amplicons == 1) as usize;
        out.push(pair);
        if specific >= s.results || out.len() >= s.results * 3 {
            break;
        }
    }
    out.sort_by(|a, b| a.penalty.total_cmp(&b.penalty));
    out.truncate(s.results);
    Ok(out)
}

/// The result of checking primers that the user already has.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub primers: Vec<Primer>,
    pub sites: Vec<Vec<Site>>,
    pub dimer: Option<Structure>,
    pub products: Vec<Product>,
    pub annealing: f64,
    pub tm_diff: f64,
}

pub fn check(g: &Genome, oligos: &[Vec<u8>], s: &PrimerSettings) -> Result<Check, String> {
    for o in oligos {
        if o.len() < 10 || o.len() > 60 {
            return Err("a primer must have 10–60 bases".into());
        }
        if o.iter().any(|b| !matches!(b, b'A' | b'C' | b'G' | b'T')) {
            return Err("write the primers with the letters A, C, G and T only".into());
        }
    }
    let refs: Vec<&[u8]> = oligos.iter().map(|o| o.as_slice()).collect();
    let sites = find_sites(g, &refs);
    let mut primers: Vec<Primer> = oligos.iter().map(|o| describe(o, 0, 0, s)).collect();
    for (p, v) in primers.iter_mut().zip(&sites) {
        p.sites = v.iter().filter(|x| x.mismatches <= 3).count();
        // place the primer on its best site
        if let Some(x) = v.iter().min_by_key(|x| (x.mismatches, x.mismatches3)) {
            p.start = x.start;
            p.end = x.start + p.seq.len() as u64;
            p.strand = x.strand;
        }
    }
    let max = (2 * s.product_max as u64).max(5000);
    let low = primers.iter().map(|p| p.tm).fold(f64::INFINITY, f64::min);
    let (dimer, products, tm_diff) = match primers.as_slice() {
        [a, b] => (Some(thermo::dimer(&oligos[0], &oligos[1], s)), products(g, a, b, &sites[0], &sites[1], max, None), round1((a.tm - b.tm).abs())),
        [a] => (None, products(g, a, a, &sites[0], &[], max, None), 0.0),
        _ => return Err("enter one or two primers".into()),
    };
    let sites = sites
        .into_iter()
        .map(|mut v| {
            v.sort_by_key(|x| (x.mismatches, x.mismatches3, x.record, x.start));
            v.truncate(200);
            v
        })
        .collect();
    Ok(Check { primers, sites, dimer, products: products.into_iter().take(200).collect(), annealing: (low - 3.0).round(), tm_diff })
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

    fn genome(seq: Vec<u8>) -> Genome {
        let mut fa = b">chr\n".to_vec();
        fa.extend(seq);
        fa.push(b'\n');
        crate::io::load_bytes("t.fa", "t.fa", fa).unwrap()
    }
    fn random(n: usize, mut x: u64) -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                b"ACGT"[(x >> 20) as usize % 4]
            })
            .collect()
    }

    #[test]
    fn sites_match_a_plain_search() {
        let s = random(60_000, 99);
        let mut p = s[1000..1021].to_vec();
        p[2] = if p[2] == b'A' { b'C' } else { b'A' };
        let mut seq = s.clone();
        let rc = reverse_complement(&p);
        seq[40_000..40_021].copy_from_slice(&rc);
        let g = genome(seq.clone());
        let mut plain = Vec::new();
        for i in 0..=seq.len() - 21 {
            for st in [1i8, -1] {
                let w = if st == 1 { seq[i..i + 21].to_vec() } else { reverse_complement(&seq[i..i + 21]) };
                let mm = w.iter().zip(&p).filter(|(a, b)| a != b).count();
                let m3 = w[16..].iter().zip(&p[16..]).filter(|(a, b)| a != b).count();
                if mm <= 5 && m3 <= 1 {
                    plain.push((i as u64, st, mm as u32, m3 as u32));
                }
            }
        }
        let got: Vec<_> = find_sites(&g, &[&p])[0].iter().map(|x| (x.start, x.strand, x.mismatches, x.mismatches3)).collect();
        let mut got = got;
        got.sort();
        plain.sort();
        assert_eq!(got, plain);
        assert!(got.contains(&(1000, 1, 1, 0)) && got.contains(&(40_000, -1, 0, 0)));
    }

    #[test]
    fn a_duplicated_gene_is_reported() {
        let mut s = random(20_000, 5);
        let copy = s[2000..3000].to_vec();
        s[12_000..13_000].copy_from_slice(&copy);
        let g = genome(s);
        let set = PrimerSettings::default();
        let dup = design(&g, 0, 2000, 3000, &set).unwrap();
        assert!(!dup.is_empty() && dup.iter().all(|p| p.amplicons == 2 && p.products[0].intended && !p.products[1].intended));
        let one = design(&g, 0, 5000, 6000, &PrimerSettings { probe: true, ..set.clone() }).unwrap();
        assert!(one.iter().all(|p| p.amplicons == 1 && p.probe.as_ref().is_some_and(|x| x.start > p.left.end && x.end < p.right.start && !x.seq.starts_with('G'))));
        // the whole region is inside the product
        let whole = design(&g, 0, 5000, 6000, &PrimerSettings { flank: 200, ..set.clone() }).unwrap();
        assert!(!whole.is_empty() && whole.iter().all(|p| p.left.end <= 5000 && p.right.start >= 6000));
        let c = check(&g, &[dup[0].left.seq.clone().into_bytes(), dup[0].right.seq.clone().into_bytes()], &set).unwrap();
        assert_eq!(c.products.len(), 2);
    }
}
