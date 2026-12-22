//! Secondary structures of primers: hairpins, self-dimers and dimers between
//! two primers, with ΔG at 37 °C and melting temperature.
//!
//! Dynamic programming over all the structures without branches, with the
//! nearest-neighbour parameters reviewed by SantaLucia and Hicks (2004): stacks
//! (SantaLucia 1998), single internal mismatches (Allawi, Peyret, SantaLucia
//! 1997-1999), terminal mismatches, dangling ends (Bommarito 2000) and the
//! initiation of hairpin, bulge and internal loops. Special tri- and tetraloop
//! bonuses are not included. The same salt correction as for the primer Tm.

use serde::Serialize;

use crate::primer::{nn, PrimerSettings};
use std::collections::HashMap;
use std::sync::OnceLock;

const MISMATCH: [(&str, f64, f64); 51] = [
    ("AG/TT", 1.0, 0.9), ("AT/TG", -2.5, -8.3), ("CG/GT", -4.1, -11.7), ("CT/GG", -2.8, -8.0),
    ("GG/CT", 3.3, 10.4), ("GG/TT", 5.8, 16.3), ("GT/CG", -4.4, -12.3), ("GT/TG", 4.1, 9.5),
    ("TG/AT", -0.1, -1.7), ("TG/GT", -1.4, -6.2), ("TT/AG", -1.3, -5.3), ("AA/TG", -0.6, -2.3),
    ("AG/TA", -0.7, -2.3), ("CA/GG", -0.7, -2.3), ("CG/GA", -4.0, -13.2), ("GA/CG", -0.6, -1.0),
    ("GG/CA", 0.5, 3.2), ("TA/AG", 0.7, 0.7), ("TG/AA", 3.0, 7.4), ("AC/TT", 0.7, 0.2),
    ("AT/TC", -1.2, -6.2), ("CC/GT", -0.8, -4.5), ("CT/GC", -1.5, -6.1), ("GC/CT", 2.3, 5.4),
    ("GT/CC", 5.2, 13.5), ("TC/AT", 1.2, 0.7), ("TT/AC", 1.0, 0.7), ("AA/TC", 2.3, 4.6),
    ("AC/TA", 5.3, 14.6), ("CA/GC", 1.9, 3.7), ("CC/GA", 0.6, -0.6), ("GA/CC", 5.2, 14.2),
    ("GC/CA", -0.7, -3.8), ("TA/AC", 3.4, 8.0), ("TC/AA", 7.6, 20.2), ("AA/TA", 1.2, 1.7),
    ("CA/GA", -0.9, -4.2), ("GA/CA", -2.9, -9.8), ("TA/AA", 4.7, 12.9), ("AC/TC", 0.0, -4.4),
    ("CC/GC", -1.5, -7.2), ("GC/CC", 3.6, 8.9), ("TC/AC", 6.1, 16.4), ("AG/TG", -3.1, -9.5),
    ("CG/GG", -4.9, -15.3), ("GG/CG", -6.0, -15.8), ("TG/AG", 1.6, 3.6), ("AT/TT", -2.7, -10.8),
    ("CT/GT", -5.0, -15.8), ("GT/CT", -2.2, -8.4), ("TT/AT", 0.2, -1.5),
];

const TERMINAL: [(&str, f64, f64); 48] = [
    ("AA/TA", -3.1, -7.8), ("TA/AA", -2.5, -6.3), ("CA/GA", -4.3, -10.7), ("GA/CA", -8.0, -22.5),
    ("AC/TC", -0.1, 0.5), ("TC/AC", -0.7, -1.3), ("CC/GC", -2.1, -5.1), ("GC/CC", -3.9, -10.6),
    ("AG/TG", -1.1, -2.1), ("TG/AG", -1.1, -2.7), ("CG/GG", -3.8, -9.5), ("GG/CG", -0.7, -19.2),
    ("AT/TT", -2.4, -6.5), ("TT/AT", -3.2, -8.9), ("CT/GT", -6.1, -16.9), ("GT/CT", -7.4, -21.2),
    ("AA/TC", -1.6, -4.0), ("AC/TA", -1.8, -3.8), ("CA/GC", -2.6, -5.9), ("CC/GA", -2.7, -6.0),
    ("GA/CC", -5.0, -13.8), ("GC/CA", -3.2, -7.1), ("TA/AC", -2.3, -5.9), ("TC/AA", -2.7, -7.0),
    ("AC/TT", -0.9, -1.7), ("AT/TC", -2.3, -6.3), ("CC/GT", -3.2, -8.0), ("CT/GC", -3.9, -10.6),
    ("GC/CT", -4.9, -13.5), ("GT/CC", -3.0, -7.8), ("TC/AT", -2.5, -6.3), ("TT/AC", -0.7, -1.2),
    ("AA/TG", -1.9, -4.4), ("AG/TA", -2.5, -5.9), ("CA/GG", -3.9, -9.6), ("CG/GA", -6.0, -15.5),
    ("GA/CG", -4.3, -11.1), ("GG/CA", -4.6, -11.4), ("TA/AG", -2.0, -4.7), ("TG/AA", -2.4, -5.8),
    ("AG/TT", -3.2, -8.7), ("AT/TG", -3.5, -9.4), ("CG/GT", -3.8, -9.0), ("CT/GG", -6.6, -18.7),
    ("GG/CT", -5.7, -15.9), ("GT/CG", -5.9, -16.1), ("TG/AT", -3.9, -10.5), ("TT/AG", -3.6, -9.8),
];

const DANGLING: [(&str, f64, f64); 32] = [
    ("AA/.T", 0.2, 2.3), ("AC/.G", -6.3, -17.1), ("AG/.C", -3.7, -10.0), ("AT/.A", -2.9, -7.6),
    ("CA/.T", 0.6, 3.3), ("CC/.G", -4.4, -12.6), ("CG/.C", -4.0, -11.9), ("CT/.A", -4.1, -13.0),
    ("GA/.T", -1.1, -1.6), ("GC/.G", -5.1, -14.0), ("GG/.C", -3.9, -10.9), ("GT/.A", -4.2, -15.0),
    ("TA/.T", -6.9, -20.0), ("TC/.G", -4.0, -10.9), ("TG/.C", -4.9, -13.8), ("TT/.A", -0.2, -0.5),
    (".A/AT", -0.7, -0.8), (".C/AG", -2.1, -3.9), (".G/AC", -5.9, -16.5), (".T/AA", -0.5, -1.1),
    (".A/CT", 4.4, 14.9), (".C/CG", -0.2, -0.1), (".G/CC", -2.6, -7.4), (".T/CA", 4.7, 14.2),
    (".A/GT", -1.6, -3.6), (".C/GG", -3.9, -11.2), (".G/GC", -3.2, -10.4), (".T/GA", -4.1, -13.1),
    (".A/TT", 2.9, 10.4), (".C/TG", -4.4, -13.1), (".G/TC", -5.2, -15.0), (".T/TA", -3.8, -12.6),
];

/// Loop initiation, ΔG at 37 °C in kcal/mol, by number of unpaired bases.
const HAIRPIN: [f64; 31] = [
    9e9, 9e9, 9e9, 3.5, 3.5, 3.3, 4.0, 4.2, 4.3, 4.5, 4.6, 4.8, 5.0, 5.05, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.78, 5.86, 5.94, 6.02, 6.1, 6.14, 6.18, 6.22, 6.26, 6.3,
];
const BULGE: [f64; 21] = [0.0, 4.0, 2.9, 3.1, 3.2, 3.3, 3.5, 3.7, 3.9, 4.1, 4.3, 4.4, 4.5, 4.65, 4.8, 4.9, 5.0, 5.1, 5.2, 5.25, 5.3];
const INTERNAL: [f64; 21] = [0.0, 0.0, 9e9, 3.2, 3.6, 4.0, 4.4, 4.6, 4.8, 4.9, 4.9, 5.05, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.85, 5.9];
const MAX_LOOP: usize = 20;
const T37: f64 = 310.15;

type Hs = (f64, f64);
const NONE: Hs = (f64::INFINITY, 0.0);

fn dg(v: Hs) -> f64 {
    v.0 - T37 * v.1 / 1000.0
}
fn add(a: Hs, b: Hs) -> Hs {
    (a.0 + b.0, a.1 + b.1)
}
/// A purely entropic free energy (loops).
fn entropic(g: f64) -> Hs {
    (0.0, -g * 1000.0 / T37)
}

fn table() -> &'static HashMap<[u8; 4], Hs> {
    static T: OnceLock<HashMap<[u8; 4], Hs>> = OnceLock::new();
    T.get_or_init(|| {
        let mut m = HashMap::new();
        for (k, h, s) in MISMATCH {
            let b = k.as_bytes();
            m.insert([b[0], b[1], b[3], b[4]], (h, s));
            m.insert([b[4], b[3], b[1], b[0]], (h, s));
        }
        m
    })
}
fn ends() -> &'static HashMap<[u8; 4], Hs> {
    static T: OnceLock<HashMap<[u8; 4], Hs>> = OnceLock::new();
    T.get_or_init(|| {
        TERMINAL
            .iter()
            .chain(DANGLING.iter())
            .map(|(k, h, s)| {
                let b = k.as_bytes();
                ([b[0], b[1], b[3], b[4]], (*h, *s))
            })
            .collect()
    })
}

fn pairs(a: u8, b: u8) -> bool {
    matches!((a, b), (b'A', b'T') | (b'T', b'A') | (b'G', b'C') | (b'C', b'G'))
}
fn at_penalty(a: u8) -> Hs {
    if a == b'A' || a == b'T' { (2.2, 6.9) } else { (0.0, 0.0) }
}
/// Terminal mismatch or dangling end to the right (3' side of `p`) of the pair p·q.
/// `pn`, `qn`: the next base on each strand, b'.' when the strand ends.
fn end_bonus(p: u8, pn: u8, q: u8, qn: u8) -> Hs {
    let v = if pn == b'.' && qn == b'.' {
        None
    } else if pn != b'.' && qn != b'.' {
        ends().get(&[p, pn, q, qn]).copied()
    } else {
        // the table lists dangling ends with the pair on the right
        ends().get(&[qn, q, pn, p]).copied()
    };
    // an unfavourable end stays open
    v.filter(|v| dg(*v) < 0.0).unwrap_or((0.0, 0.0))
}

/// Energy of the step from the pair p1·q1 to the pair p2·q2, with `a` unpaired
/// bases on the strand of p and `b` on the other. `at` reads the bases inside the loop.
#[allow(clippy::too_many_arguments)]
fn step(p1: u8, q1: u8, p2: u8, q2: u8, a: usize, b: usize, m: [u8; 4], salt: f64) -> Hs {
    let s = |v: Hs, n: f64| (v.0, v.1 + n * salt);
    match (a, b) {
        (0, 0) => nn(p1, p2).map_or(NONE, |v| s(v, 1.0)),
        (1, 1) => {
            let t = table();
            match (t.get(&[p1, m[0], q1, m[1]]), t.get(&[m[0], p2, m[1], q2])) {
                (Some(x), Some(y)) => s(add(*x, *y), 2.0),
                _ => NONE,
            }
        }
        (0, n) | (n, 0) => {
            let g = entropic(BULGE[n]);
            if n == 1 {
                nn(p1, p2).map_or(NONE, |v| s(add(v, g), 1.0))
            } else {
                add(g, add(at_penalty(p1), at_penalty(p2)))
            }
        }
        _ => {
            let g = entropic(INTERNAL[a + b] + 0.3 * a.abs_diff(b) as f64);
            // m: first unpaired bases after p1·q1, then the ones before p2·q2
            add(g, add(end_bonus(p1, m[0], q1, m[1]), end_bonus(q2, m[3], p2, m[2])))
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Structure {
    /// kcal/mol at 37 °C (0 = no stable structure)
    pub dg: f64,
    /// melting temperature, °C (None = no structure)
    pub tm: Option<f64>,
    /// base pairs
    pub pairs: usize,
    /// the 3' end of a primer takes part in the structure (it could be extended)
    pub end3: bool,
    /// drawing, one text per line
    pub drawing: Vec<String>,
}

fn salt_term(s: &PrimerSettings) -> f64 {
    let na = (s.na_mm + 120.0 * (s.mg_mm - s.dntp_mm).max(0.0).sqrt()) / 1000.0;
    0.368 * na.ln()
}

fn round(v: f64, k: f64) -> f64 {
    (v * k).round() / k
}

/// Most stable duplex of two oligos, both written 5'→3'.
pub fn dimer(x: &[u8], y5: &[u8], s: &PrimerSettings) -> Structure {
    let y: Vec<u8> = y5.iter().rev().copied().collect(); // 3'→5'
    let (n, m) = (x.len(), y.len());
    let salt = salt_term(s);
    let xs = |i: isize| if i < 0 || i >= n as isize { b'.' } else { x[i as usize] };
    let ys = |j: isize| if j < 0 || j >= m as isize { b'.' } else { y[j as usize] };
    let mut e = vec![NONE; n * m];
    let mut from = vec![usize::MAX; n * m];
    let mut best = (0.0, NONE, usize::MAX);
    for i in 0..n {
        for j in 0..m {
            if !pairs(x[i], y[j]) {
                continue;
            }
            let (ii, jj) = (i as isize, j as isize);
            // start here: initiation, weak end, bases before the pair
            let mut v = add((0.2, -5.7), add(at_penalty(x[i]), end_bonus(y[j], ys(jj - 1), x[i], xs(ii - 1))));
            let mut p = usize::MAX;
            for a in 0..=i.saturating_sub(1).min(MAX_LOOP) {
                for b in 0..=j.saturating_sub(1).min(MAX_LOOP - a) {
                    if i < a + 1 || j < b + 1 {
                        continue;
                    }
                    let (k, l) = (i - a - 1, j - b - 1);
                    let q = k * m + l;
                    if e[q].0.is_infinite() {
                        continue;
                    }
                    let w = add(e[q], step(x[k], y[l], x[i], y[j], a, b, [x[k + 1], y[l + 1], x[i - 1], y[j - 1]], salt));
                    if w.0.is_finite() && dg(w) < dg(v) {
                        v = w;
                        p = q;
                    }
                }
            }
            e[i * m + j] = v;
            from[i * m + j] = p;
            let t = add(v, add(at_penalty(x[i]), end_bonus(x[i], xs(ii + 1), y[j], ys(jj + 1))));
            if dg(t) < best.0 {
                best = (dg(t), t, i * m + j);
            }
        }
    }
    if best.2 == usize::MAX {
        return Structure::default();
    }
    let mut path = Vec::new();
    let mut q = best.2;
    while q != usize::MAX {
        path.push((q / m, q % m));
        q = from[q];
    }
    path.reverse();
    let rc: Vec<u8> = crate::seq::reverse_complement(x);
    let palindrome = x == y5 && rc == x;
    let ct = s.oligo_nm * 1e-9 / if palindrome { 1.0 } else { 4.0 };
    let (h, ds) = (best.1 .0, best.1 .1 - if palindrome { 1.4 } else { 0.0 });
    let tm = h * 1000.0 / (ds + 1.9872 * ct.ln()) - 273.15;
    let end3 = path.iter().any(|&(i, j)| i == n - 1 || j == 0);
    Structure { dg: round(best.0, 100.0), tm: Some(round(tm, 10.0)), pairs: path.len(), end3, drawing: draw_dimer(x, &y, &path) }
}

fn draw_dimer(x: &[u8], y: &[u8], path: &[(usize, usize)]) -> Vec<String> {
    let (i0, j0) = path[0];
    let pad = i0.max(j0);
    let (mut a, mut b, mut c) = (" ".repeat(pad - i0), " ".repeat(pad), " ".repeat(pad - j0));
    let put = |t: &mut String, s: &[u8]| t.push_str(std::str::from_utf8(s).unwrap_or("?"));
    put(&mut a, &x[..i0]);
    put(&mut c, &y[..j0]);
    for (k, &(i, j)) in path.iter().enumerate() {
        a.push(x[i] as char);
        c.push(y[j] as char);
        b.push('|');
        if let Some(&(i2, j2)) = path.get(k + 1) {
            let (g, h) = (i2 - i - 1, j2 - j - 1);
            let w = g.max(h);
            put(&mut a, &x[i + 1..i2]);
            put(&mut c, &y[j + 1..j2]);
            a.push_str(&"-".repeat(w - g));
            c.push_str(&"-".repeat(w - h));
            b.push_str(&" ".repeat(w));
        }
    }
    let &(i, j) = path.last().unwrap();
    put(&mut a, &x[i + 1..]);
    put(&mut c, &y[j + 1..]);
    vec![format!("5' {a} 3'"), format!("   {b}"), format!("3' {c} 5'")]
}

/// Most stable hairpin of an oligo.
pub fn hairpin(x: &[u8], s: &PrimerSettings) -> Structure {
    let n = x.len();
    let salt = salt_term(s);
    let at = |i: isize| if i < 0 || i >= n as isize { b'.' } else { x[i as usize] };
    let mut e = vec![NONE; n * n];
    let mut from = vec![usize::MAX; n * n];
    let mut best = (0.0, NONE, usize::MAX);
    for span in 4..n {
        for i in 0..n - span {
            let j = i + span;
            if !pairs(x[i], x[j]) {
                continue;
            }
            let size = j - i - 1;
            // the loop closed by i·j
            let mut v = entropic(if size <= 30 { HAIRPIN[size] } else { 6.3 + 1.75 * 1.9872e-3 * T37 * (size as f64 / 30.0).ln() });
            v = add(v, if size == 3 { at_penalty(x[i]) } else { end_bonus(x[i], x[i + 1], x[j], x[j - 1]) });
            let mut p = usize::MAX;
            for a in 0..=MAX_LOOP {
                for b in 0..=MAX_LOOP - a {
                    let (k, l) = (i + a + 1, j as isize - b as isize - 1);
                    if l <= k as isize + 3 {
                        break;
                    }
                    let l = l as usize;
                    let q = k * n + l;
                    if e[q].0.is_infinite() {
                        continue;
                    }
                    let w = add(e[q], step(x[i], x[j], x[k], x[l], a, b, [x[i + 1], x[j - 1], x[k - 1], x[l + 1]], salt));
                    if w.0.is_finite() && dg(w) < dg(v) {
                        v = w;
                        p = q;
                    }
                }
            }
            e[i * n + j] = v;
            from[i * n + j] = p;
            let t = add(v, add(at_penalty(x[i]), end_bonus(x[j], at(j as isize + 1), x[i], at(i as isize - 1))));
            if dg(t) < best.0 {
                best = (dg(t), t, i * n + j);
            }
        }
    }
    if best.2 == usize::MAX {
        return Structure::default();
    }
    let mut marks = vec![b'.'; n];
    let (mut q, mut count, mut end3) = (best.2, 0, false);
    while q != usize::MAX {
        let (i, j) = (q / n, q % n);
        marks[i] = b'(';
        marks[j] = b')';
        end3 |= j == n - 1;
        count += 1;
        q = from[q];
    }
    let tm = best.1 .0 * 1000.0 / best.1 .1 - 273.15;
    Structure {
        dg: round(best.0, 100.0),
        tm: Some(round(tm, 10.0)),
        pairs: count,
        end3,
        drawing: vec![format!("5' {} 3'", String::from_utf8_lossy(x)), format!("   {}", String::from_utf8_lossy(&marks))],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn perfect_duplex_agrees_with_the_primer_tm() {
        let s = PrimerSettings::default();
        let a = b"AGCGGATAACAATTTCACAC";
        let d = dimer(a, &crate::seq::reverse_complement(a), &s);
        assert_eq!(d.pairs, 20);
        assert!((d.tm.unwrap() - crate::primer::tm(a, &s)).abs() < 1.0);
    }

    #[test]
    fn hairpin_is_found_and_drawn() {
        let h = hairpin(b"GGGGCAAAAGCCCC", &PrimerSettings::default());
        assert_eq!(h.drawing[1], "   (((((....)))))");
        assert!(h.dg < -1.0 && h.end3);
        assert!(hairpin(b"ACACACACACACACACAC", &PrimerSettings::default()).tm.is_none());
    }
}
