//! Local homology search, BLAST-like, with no external program.
//!
//! * Proteins (blastp-like): 3-letter words with a BLOSUM62 neighbourhood
//!   (threshold T = 11), two hits on the same diagonal within 40 residues,
//!   ungapped X-drop extension (gap trigger ≈ 22 bits), then a full
//!   Smith–Waterman alignment with affine gaps (BLOSUM62, open 11, extend 1).
//! * Nucleotides (blastn-like): exact 11-mers, ungapped X-drop extension,
//!   then Smith–Waterman in a window around the seed (+2/−3, open 5, extend 2),
//!   both strands.
//!
//! E-values use the Karlin–Altschul statistics of the same scoring systems as
//! NCBI BLAST (E = K·m·n·e^(−λS), bit score = (λS − ln K)/ln 2), with the whole
//! database length as n. Scores and E-values are close to BLAST's but not
//! identical (BLAST corrects lengths and composition); the ranking of hits is
//! what matters.

use serde::Serialize;

// ---------- scoring ----------

/// Amino-acid order of the BLOSUM62 matrix below.
pub const AA: &[u8; 24] = b"ARNDCQEGHILKMFPSTWYVBZX*";

#[rustfmt::skip]
const BLOSUM62: [[i8; 24]; 24] = [
    [ 4,-1,-2,-2, 0,-1,-1, 0,-2,-1,-1,-1,-1,-2,-1, 1, 0,-3,-2, 0,-2,-1, 0,-4],
    [-1, 5, 0,-2,-3, 1, 0,-2, 0,-3,-2, 2,-1,-3,-2,-1,-1,-3,-2,-3,-1, 0,-1,-4],
    [-2, 0, 6, 1,-3, 0, 0, 0, 1,-3,-3, 0,-2,-3,-2, 1, 0,-4,-2,-3, 3, 0,-1,-4],
    [-2,-2, 1, 6,-3, 0, 2,-1,-1,-3,-4,-1,-3,-3,-1, 0,-1,-4,-3,-3, 4, 1,-1,-4],
    [ 0,-3,-3,-3, 9,-3,-4,-3,-3,-1,-1,-3,-1,-2,-3,-1,-1,-2,-2,-1,-3,-3,-2,-4],
    [-1, 1, 0, 0,-3, 5, 2,-2, 0,-3,-2, 1, 0,-3,-1, 0,-1,-2,-1,-2, 0, 3,-1,-4],
    [-1, 0, 0, 2,-4, 2, 5,-2, 0,-3,-3, 1,-2,-3,-1, 0,-1,-3,-2,-2, 1, 4,-1,-4],
    [ 0,-2, 0,-1,-3,-2,-2, 6,-2,-4,-4,-2,-3,-3,-2, 0,-2,-2,-3,-3,-1,-2,-1,-4],
    [-2, 0, 1,-1,-3, 0, 0,-2, 8,-3,-3,-1,-2,-1,-2,-1,-2,-2, 2,-3, 0, 0,-1,-4],
    [-1,-3,-3,-3,-1,-3,-3,-4,-3, 4, 2,-3, 1, 0,-3,-2,-1,-3,-1, 3,-3,-3,-1,-4],
    [-1,-2,-3,-4,-1,-2,-3,-4,-3, 2, 4,-2, 2, 0,-3,-2,-1,-2,-1, 1,-4,-3,-1,-4],
    [-1, 2, 0,-1,-3, 1, 1,-2,-1,-3,-2, 5,-1,-3,-1, 0,-1,-3,-2,-2, 0, 1,-1,-4],
    [-1,-1,-2,-3,-1, 0,-2,-3,-2, 1, 2,-1, 5, 0,-2,-1,-1,-1,-1, 1,-3,-1,-1,-4],
    [-2,-3,-3,-3,-2,-3,-3,-3,-1, 0, 0,-3, 0, 6,-4,-2,-2, 1, 3,-1,-3,-3,-1,-4],
    [-1,-2,-2,-1,-3,-1,-1,-2,-2,-3,-3,-1,-2,-4, 7,-1,-1,-4,-3,-2,-2,-1,-2,-4],
    [ 1,-1, 1, 0,-1, 0, 0, 0,-1,-2,-2, 0,-1,-2,-1, 4, 1,-3,-2,-2, 0, 0, 0,-4],
    [ 0,-1, 0,-1,-1,-1,-1,-2,-2,-1,-1,-1,-1,-2,-1, 1, 5,-2,-2, 0,-1,-1, 0,-4],
    [-3,-3,-4,-4,-2,-2,-3,-2,-2,-3,-2,-3,-1, 1,-4,-3,-2,11, 2,-3,-4,-3,-2,-4],
    [-2,-2,-2,-3,-2,-1,-2,-3, 2,-1,-1,-2,-1, 3,-3,-2,-2, 2, 7,-1,-3,-2,-1,-4],
    [ 0,-3,-3,-3,-1,-2,-2,-3,-3, 3, 1,-2, 1,-1,-2,-2, 0,-3,-1, 4,-3,-2,-1,-4],
    [-2,-1, 3, 4,-3, 0, 1,-1, 0,-3,-4, 0,-3,-3,-2, 0,-1,-4,-3,-3, 4, 1,-1,-4],
    [-1, 0, 0, 1,-3, 3, 4,-2, 0,-3,-3, 1,-1,-3,-1, 0,-1,-3,-2,-2, 1, 4,-1,-4],
    [ 0,-1,-1,-1,-2,-1,-1,-1,-1,-1,-1,-1,-1,-1,-2, 0, 0,-2,-1,-1,-1,-1,-1,-4],
    [-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4,-4, 1],
];

const X_AA: u8 = 22;

fn aa_code(b: u8) -> u8 {
    match b.to_ascii_uppercase() {
        b'U' => 4,  // selenocysteine scored as C
        b'O' => 11, // pyrrolysine scored as K
        b'J' => X_AA,
        c => AA.iter().position(|&x| x == c).map(|p| p as u8).unwrap_or(X_AA),
    }
}

/// Protein letters to matrix indices (unknown letters become X).
pub fn encode_protein(p: &[u8]) -> Vec<u8> {
    p.iter().filter(|b| !b.is_ascii_whitespace()).map(|&b| aa_code(b)).collect()
}

/// DNA letters to 0..3 (A C G T); anything else (N, IUPAC codes) is 4.
pub fn encode_dna(s: &[u8]) -> Vec<u8> {
    s.iter()
        .filter(|b| !b.is_ascii_whitespace())
        .map(|b| match b.to_ascii_uppercase() {
            b'A' => 0,
            b'C' => 1,
            b'G' => 2,
            b'T' | b'U' => 3,
            _ => 4,
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Scoring {
    gap_open: i32,
    gap_extend: i32,
    lambda: f64,
    k: f64,
}

/// BLOSUM62, gaps 11/1 (NCBI blastp default) — gapped Karlin–Altschul parameters.
const PROT: Scoring = Scoring { gap_open: 11, gap_extend: 1, lambda: 0.267, k: 0.041 };
/// +2/−3, gaps 5/2 (NCBI blastn default) — gapped Karlin–Altschul parameters.
const DNA: Scoring = Scoring { gap_open: 5, gap_extend: 2, lambda: 0.625, k: 0.41 };
const DNA_MATCH: i32 = 2;
const DNA_MISMATCH: i32 = -3;

#[inline]
fn pscore(a: u8, b: u8) -> i32 {
    BLOSUM62[a as usize][b as usize] as i32
}
#[inline]
fn nscore(a: u8, b: u8) -> i32 {
    if a < 4 && a == b {
        DNA_MATCH
    } else {
        DNA_MISMATCH
    }
}

// ---------- Smith–Waterman with affine gaps and traceback ----------

/// One local alignment: 0-based half-open ranges on query and subject.
#[derive(Debug, Clone)]
pub struct Aln {
    pub score: i32,
    pub q_start: usize,
    pub q_end: usize,
    pub s_start: usize,
    pub s_end: usize,
    /// aligned columns, identical columns, positive columns (score > 0), gap columns
    pub length: usize,
    pub identities: usize,
    pub positives: usize,
    pub gaps: usize,
    /// alignment rows: query, middle line, subject (letters as given)
    pub q_row: Vec<u8>,
    pub mid: Vec<u8>,
    pub s_row: Vec<u8>,
}

/// Gotoh local alignment of encoded `q` against encoded `s`.
/// `letters` turns codes back into letters for the printed rows.
fn smith_waterman(q: &[u8], s: &[u8], sc: &dyn Fn(u8, u8) -> i32, gaps: &Scoring, letters: &[u8], unknown: u8) -> Option<Aln> {
    let (m, n) = (q.len(), s.len());
    if m == 0 || n == 0 || (m as u64) * (n as u64) > 400_000_000 {
        return None;
    }
    let (go, ge) = (gaps.gap_open + gaps.gap_extend, gaps.gap_extend);
    const NEG: i32 = i32::MIN / 4;
    // traceback bits: 0..1 = H source (0 none, 1 diag, 2 E, 3 F); 4 = E extends; 8 = F extends
    let w = n + 1;
    let mut tb = vec![0u8; (m + 1) * w];
    let mut h_prev = vec![0i32; w];
    let mut h_cur = vec![0i32; w];
    let mut f_col = vec![NEG; w]; // F: gap in the query (vertical), per column
    let (mut best, mut bi, mut bj) = (0i32, 0usize, 0usize);
    for i in 1..=m {
        let qi = q[i - 1];
        let mut e = NEG; // E: gap in the subject (horizontal), along the row
        h_cur[0] = 0;
        let row = i * w;
        for j in 1..=n {
            let mut t = 0u8;
            // E (horizontal)
            let e_open = h_cur[j - 1] - go;
            let e_ext = e - ge;
            if e_ext > e_open {
                e = e_ext;
                t |= 4;
            } else {
                e = e_open;
            }
            // F (vertical)
            let f_open = h_prev[j] - go;
            let f_ext = f_col[j] - ge;
            let f = if f_ext > f_open {
                t |= 8;
                f_ext
            } else {
                f_open
            };
            f_col[j] = f;
            let d = h_prev[j - 1] + sc(qi, s[j - 1]);
            let mut h = 0;
            if d > h {
                h = d;
                t |= 1;
            }
            if e > h {
                h = e;
                t = (t & !3) | 2;
            }
            if f > h {
                h = f;
                t = (t & !3) | 3;
            }
            h_cur[j] = h;
            tb[row + j] = t;
            if h > best {
                best = h;
                bi = i;
                bj = j;
            }
        }
        std::mem::swap(&mut h_prev, &mut h_cur);
    }
    if best <= 0 {
        return None;
    }
    // traceback
    let (mut i, mut j) = (bi, bj);
    let (mut qr, mut mr, mut sr) = (Vec::new(), Vec::new(), Vec::new());
    let (mut ident, mut pos, mut gapc) = (0, 0, 0);
    let mut state = 0u8; // 0 = H, 2 = in E, 3 = in F
    while i > 0 && j > 0 {
        let t = tb[i * w + j];
        match state {
            0 => match t & 3 {
                0 => break,
                1 => {
                    let (a, b) = (q[i - 1], s[j - 1]);
                    qr.push(letters[a as usize]);
                    sr.push(letters[b as usize]);
                    let scv = sc(a, b);
                    if a == b && a < unknown {
                        ident += 1;
                        pos += 1;
                        mr.push(letters[a as usize]);
                    } else if scv > 0 {
                        pos += 1;
                        mr.push(b'+');
                    } else {
                        mr.push(b' ');
                    }
                    i -= 1;
                    j -= 1;
                }
                s2 => state = s2,
            },
            2 => {
                // gap in query: subject letter against '-'
                qr.push(b'-');
                sr.push(letters[s[j - 1] as usize]);
                mr.push(b' ');
                gapc += 1;
                let ext = t & 4 != 0;
                j -= 1;
                if !ext {
                    state = 0;
                }
            }
            _ => {
                qr.push(letters[q[i - 1] as usize]);
                sr.push(b'-');
                mr.push(b' ');
                gapc += 1;
                let ext = t & 8 != 0;
                i -= 1;
                if !ext {
                    state = 0;
                }
            }
        }
    }
    qr.reverse();
    mr.reverse();
    sr.reverse();
    Some(Aln {
        score: best,
        q_start: i,
        q_end: bi,
        s_start: j,
        s_end: bj,
        length: qr.len(),
        identities: ident,
        positives: pos,
        gaps: gapc,
        q_row: qr,
        mid: mr,
        s_row: sr,
    })
}

/// Smith–Waterman score only, between diagonals `dlo` and `dhi`
/// (subject position − query position): fast filter before the full alignment.
fn banded_score(profile: &[Vec<i32>], m: usize, s: &[u8], dlo: i64, dhi: i64, gaps: &Scoring) -> i32 {
    let (go, ge) = (gaps.gap_open + gaps.gap_extend, gaps.gap_extend);
    const NEG: i32 = i32::MIN / 4;
    let n = s.len() as i64;
    let mut h_prev = vec![0i32; s.len() + 1];
    let mut h_cur = vec![0i32; s.len() + 1];
    let mut f_col = vec![NEG; s.len() + 1];
    let mut best = 0;
    for i in 1..=m as i64 {
        let lo = (i + dlo).max(1);
        let hi = (i + dhi).min(n);
        if lo > hi {
            continue;
        }
        let prof_row = |c: u8| profile[c as usize][(i - 1) as usize];
        let mut e = NEG;
        h_cur[(lo - 1) as usize] = 0;
        for j in lo..=hi {
            let j = j as usize;
            e = (e - ge).max(h_cur[j - 1] - go);
            let f = (f_col[j] - ge).max(h_prev[j] - go);
            f_col[j] = f;
            let h = (h_prev[j - 1] + prof_row(s[j - 1])).max(e).max(f).max(0);
            h_cur[j] = h;
            best = best.max(h);
        }
        // cells right of the band must not leak into the next row
        if (hi as usize) < s.len() {
            h_cur[hi as usize + 1] = 0;
            f_col[hi as usize + 1] = NEG;
        }
        std::mem::swap(&mut h_prev, &mut h_cur);
    }
    best
}

fn bits(sc: &Scoring, raw: i32) -> f64 {
    (sc.lambda * raw as f64 - sc.k.ln()) / std::f64::consts::LN_2
}
fn evalue(sc: &Scoring, raw: i32, m: usize, n: u64) -> f64 {
    sc.k * m as f64 * n as f64 * (-sc.lambda * raw as f64).exp()
}

// ---------- protein database ----------

/// Proteins of one genome, encoded for the search.
pub struct ProteinDb {
    /// feature id of each protein
    pub ids: Vec<u32>,
    pub seqs: Vec<Vec<u8>>,
    pub total: u64,
}

const WORDS: usize = 20 * 20 * 20;

#[inline]
fn word3(s: &[u8], i: usize) -> Option<usize> {
    let (a, b, c) = (s[i], s[i + 1], s[i + 2]);
    if a < 20 && b < 20 && c < 20 {
        Some(a as usize * 400 + b as usize * 20 + c as usize)
    } else {
        None
    }
}

impl ProteinDb {
    /// `items`: (feature id, protein letters)
    pub fn build(items: Vec<(u32, String)>) -> ProteinDb {
        let mut ids = Vec::with_capacity(items.len());
        let mut seqs = Vec::with_capacity(items.len());
        for (id, p) in items {
            let e = encode_protein(p.trim_end_matches('*').as_bytes());
            if e.len() >= 5 {
                ids.push(id);
                seqs.push(e);
            }
        }
        let total = seqs.iter().map(|s| s.len() as u64).sum();
        ProteinDb { ids, seqs, total }
    }
}

/// A database hit before it is described for the interface.
pub struct Hit {
    pub db: usize,
    /// protein index in the database (protein search) or record index (DNA search)
    pub target: usize,
    /// −1 when the query matches the reverse strand (DNA search)
    pub strand: i8,
    pub aln: Aln,
    pub bits: f64,
    pub evalue: f64,
}

/// blastp-like search of one encoded protein against several databases.
pub fn search_protein(q: &[u8], dbs: &[&ProteinDb], max_evalue: f64, max_hits: usize) -> Vec<Hit> {
    const T: i32 = 11; // neighbourhood word threshold
    const A: i64 = 40; // two-hit window
    const XDROP: i32 = 16; // ungapped X-drop (≈ 7 bits)
    const TRIGGER: i32 = 41; // ungapped score that triggers a gapped alignment (≈ 22 bits)
    let m = q.len();
    if m < 3 {
        return Vec::new();
    }
    let n_total: u64 = dbs.iter().map(|d| d.total).sum::<u64>().max(1);
    // lookup table: for every word, the query positions whose neighbourhood contains it
    let mut lists: Vec<Vec<u16>> = vec![Vec::new(); WORDS];
    if m > u16::MAX as usize {
        return Vec::new();
    }
    for i in 0..m - 2 {
        let (q0, q1, q2) = (q[i] as usize, q[i + 1] as usize, q[i + 2] as usize);
        if q0 >= 23 || q1 >= 23 || q2 >= 23 {
            continue;
        }
        let max1 = (0..20).map(|b| BLOSUM62[q1][b] as i32).max().unwrap_or(0);
        let max2 = (0..20).map(|c| BLOSUM62[q2][c] as i32).max().unwrap_or(0);
        for a in 0..20 {
            let s0 = BLOSUM62[q0][a] as i32;
            if s0 + max1 + max2 < T {
                continue;
            }
            for b in 0..20 {
                let s1 = s0 + BLOSUM62[q1][b] as i32;
                if s1 + max2 < T {
                    continue;
                }
                for c in 0..20 {
                    if s1 + BLOSUM62[q2][c] as i32 >= T {
                        lists[a * 400 + b * 20 + c].push(i as u16);
                    }
                }
            }
        }
    }
    // query profile: score of every query position against each letter
    let profile: Vec<Vec<i32>> = (0..24).map(|c| q.iter().map(|&a| BLOSUM62[a as usize][c] as i32).collect()).collect();
    let mut look_off = vec![0u32; WORDS + 1];
    for w in 0..WORDS {
        look_off[w + 1] = look_off[w] + lists[w].len() as u32;
    }
    let look: Vec<u16> = lists.into_iter().flatten().collect();
    let mut hits = Vec::new();
    // per diagonal of the current subject: query position of the last word hit and end of the last extension
    let mut last: Vec<i32> = Vec::new();
    let mut ext_end: Vec<i32> = Vec::new();
    for (di, db) in dbs.iter().enumerate() {
        for (p, s) in db.seqs.iter().enumerate() {
            let n = s.len();
            if n < 3 {
                continue;
            }
            let nd = n + m + 1;
            last.clear();
            last.resize(nd, i32::MIN / 2);
            ext_end.clear();
            ext_end.resize(nd, 0);
            let mut best_ungapped = 0i32;
            // diagonals of the best ungapped segments (a repeated domain gives several): bands of the filter
            let mut diags: [(i32, i64); 3] = [(0, 0); 3];
            for sj in 0..n - 2 {
                let Some(w) = word3(s, sj) else { continue };
                let (a, b) = (look_off[w] as usize, look_off[w + 1] as usize);
                for &qi in &look[a..b] {
                    let qi = qi as usize;
                    let slot = sj + m - qi;
                    if (qi as i32) < ext_end[slot] {
                        continue; // inside an extension already done on this diagonal
                    }
                    let dist = qi as i64 - last[slot] as i64;
                    if dist > A {
                        last[slot] = qi as i32; // first hit: wait for a second one
                        continue;
                    }
                    if dist < 3 {
                        continue; // overlaps the previous word
                    }
                    // second hit within A on the same diagonal: ungapped X-drop extension
                    let (mut score, mut best) = (0i32, 0i32);
                    let mut right_end = qi;
                    let (mut x, mut y) = (qi, sj);
                    while x < m && y < n {
                        score += pscore(q[x], s[y]);
                        if score > best {
                            best = score;
                            right_end = x;
                        } else if best - score > XDROP {
                            break;
                        }
                        x += 1;
                        y += 1;
                    }
                    let (mut lscore, mut lbest) = (best, best);
                    let (mut x, mut y) = (qi as i64 - 1, sj as i64 - 1);
                    while x >= 0 && y >= 0 {
                        lscore += pscore(q[x as usize], s[y as usize]);
                        if lscore > lbest {
                            lbest = lscore;
                        } else if lbest - lscore > XDROP {
                            break;
                        }
                        x -= 1;
                        y -= 1;
                    }
                    ext_end[slot] = right_end as i32 + 1;
                    last[slot] = qi as i32;
                    best_ungapped = best_ungapped.max(lbest);
                    let d = sj as i64 - qi as i64;
                    if let Some(k) = diags.iter().position(|x| x.0 > 0 && (x.1 - d).abs() <= 24) {
                        diags[k].0 = diags[k].0.max(lbest);
                    } else if lbest > diags[2].0 {
                        diags[2] = (lbest, d);
                    }
                    diags.sort_by(|a, b| b.0.cmp(&a.0));
                }
            }
            if best_ungapped < TRIGGER {
                continue;
            }
            // cheap banded score first; the full alignment only for subjects that can pass
            let band = diags.iter().filter(|x| x.0 >= TRIGGER * 3 / 4).map(|x| banded_score(&profile, m, s, x.1 - 48, x.1 + 48, &PROT)).max().unwrap_or(0);
            if evalue(&PROT, band, m, n_total) > max_evalue * 1e3 {
                continue;
            }
            if let Some(aln) = smith_waterman(q, s, &|a, b| pscore(a, b), &PROT, AA, X_AA) {
                let e = evalue(&PROT, aln.score, m, n_total);
                if e <= max_evalue {
                    hits.push(Hit { db: di, target: p, strand: 1, bits: bits(&PROT, aln.score), evalue: e, aln });
                }
            }
        }
    }
    hits.sort_by(|a, b| a.evalue.partial_cmp(&b.evalue).unwrap_or(std::cmp::Ordering::Equal).then(b.aln.score.cmp(&a.aln.score)));
    hits.truncate(max_hits);
    hits
}

// ---------- nucleotide search ----------

const NT: &[u8; 5] = b"ACGTN";
const NT_WORD: usize = 11;
/// ungapped score (≈ 27 bits, as BLAST's gap trigger) that starts a gapped alignment
const UNGAPPED_TRIGGER: i32 = 28;

fn revcomp_codes(s: &[u8]) -> Vec<u8> {
    s.iter().rev().map(|&c| if c < 4 { 3 - c } else { 4 }).collect()
}

/// blastn-like search of one encoded DNA query against the records of
/// several genomes (`dbs[d][r]` = encoded sequence of record r of genome d).
pub fn search_dna(q: &[u8], dbs: &[Vec<Vec<u8>>], max_evalue: f64, max_hits: usize) -> Vec<Hit> {
    let m = q.len();
    if m < NT_WORD {
        return Vec::new();
    }
    let n_total: u64 = dbs.iter().flat_map(|d| d.iter()).map(|r| r.len() as u64).sum::<u64>().max(1);
    let mask: u32 = (1 << (2 * NT_WORD)) - 1;
    let mut hits: Vec<Hit> = Vec::new();
    let rc = revcomp_codes(q);
    let prof = |x: &[u8]| -> Vec<Vec<i32>> { (0..5u8).map(|c| x.iter().map(|&a| nscore(a, c)).collect()).collect() };
    let profile = [prof(q), prof(&rc)];
    for strand in [1i8, -1] {
        let qs = if strand == 1 { q.to_vec() } else { rc.clone() };
        // index of the query words
        let mut index: std::collections::HashMap<u32, Vec<u32>> = std::collections::HashMap::new();
        let (mut code, mut valid) = (0u32, 0usize);
        for (i, &c) in qs.iter().enumerate() {
            if c > 3 {
                valid = 0;
                continue;
            }
            code = ((code << 2) | c as u32) & mask;
            valid += 1;
            if valid >= NT_WORD {
                index.entry(code).or_default().push((i + 1 - NT_WORD) as u32);
            }
        }
        if index.is_empty() {
            continue;
        }
        for (di, recs) in dbs.iter().enumerate() {
            for (ri, s) in recs.iter().enumerate() {
                // subject intervals already covered by an alignment on this strand
                let mut done: Vec<(usize, usize)> = Vec::new();
                let (mut code, mut valid) = (0u32, 0usize);
                // per diagonal: subject position where the last extension ended
                let mut ext: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
                let mut aligned = 0usize;
                for (j, &c) in s.iter().enumerate() {
                    if c > 3 {
                        valid = 0;
                        continue;
                    }
                    code = ((code << 2) | c as u32) & mask;
                    valid += 1;
                    if valid < NT_WORD {
                        continue;
                    }
                    let Some(qpos) = index.get(&code) else { continue };
                    let sj = j + 1 - NT_WORD;
                    if done.iter().any(|&(a, b)| sj >= a && sj < b) {
                        continue;
                    }
                    for &qi in qpos {
                        let qi = qi as usize;
                        let diag = sj as i64 - qi as i64;
                        if ext.get(&diag).is_some_and(|&e| sj < e) {
                            continue;
                        }
                        // ungapped X-drop extension of the seed
                        let (mut sc, mut best) = (0i32, 0i32);
                        let (mut x, mut y) = (qi, sj);
                        let mut right = sj;
                        while x < m && y < s.len() {
                            sc += nscore(qs[x], s[y]);
                            if sc > best {
                                best = sc;
                                right = y + 1;
                            } else if best - sc > 20 {
                                break;
                            }
                            x += 1;
                            y += 1;
                        }
                        let (mut lsc, mut lbest) = (best, best);
                        let (mut x, mut y) = (qi as i64 - 1, sj as i64 - 1);
                        while x >= 0 && y >= 0 {
                            lsc += nscore(qs[x as usize], s[y as usize]);
                            if lsc > lbest {
                                lbest = lsc;
                            } else if lbest - lsc > 20 {
                                break;
                            }
                            x -= 1;
                            y -= 1;
                        }
                        ext.insert(diag, right.max(sj + NT_WORD));
                        if lbest < UNGAPPED_TRIGGER {
                            continue;
                        }
                        // window of the subject around this diagonal, for the whole query
                        let pad = 32 + m / 20;
                        let lo = (diag - pad as i64).max(0) as usize;
                        let hi = ((diag + m as i64 + pad as i64).max(0) as usize).min(s.len());
                        if hi <= lo {
                            continue;
                        }
                        let win = &s[lo..hi];
                        let rd = diag - lo as i64;
                        let band = banded_score(&profile[if strand == 1 { 0 } else { 1 }], m, win, rd - 32, rd + 32, &DNA);
                        if evalue(&DNA, band, m, n_total) > max_evalue * 1e3 {
                            continue;
                        }
                        let Some(mut aln) = smith_waterman(&qs, win, &|a, b| nscore(a, b), &DNA, NT, 4) else { continue };
                        aln.s_start += lo;
                        aln.s_end += lo;
                        done.push((aln.s_start, aln.s_end.max(sj + 1)));
                        aligned += 1;
                        let e = evalue(&DNA, aln.score, m, n_total);
                        if e <= max_evalue {
                            if strand == -1 {
                                // report query coordinates on the query as given
                                let (a, b) = (m - aln.q_end, m - aln.q_start);
                                aln.q_start = a;
                                aln.q_end = b;
                            }
                            hits.push(Hit { db: di, target: ri, strand, bits: bits(&DNA, aln.score), evalue: e, aln });
                        }
                        break;
                    }
                    if aligned > max_hits * 4 {
                        break; // a repeat present many times: enough
                    }
                }
            }
        }
    }
    hits.sort_by(|a, b| a.evalue.partial_cmp(&b.evalue).unwrap_or(std::cmp::Ordering::Equal).then(b.aln.score.cmp(&a.aln.score)));
    hits.truncate(max_hits);
    hits
}

/// Reads FASTA text (or a bare sequence) into (name, sequence) pairs.
pub fn parse_fasta(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(h) = l.strip_prefix('>') {
            out.push((h.trim().to_string(), String::new()));
        } else if !l.is_empty() && !l.starts_with(';') {
            if out.is_empty() {
                out.push((String::from("query"), String::new()));
            }
            let seq: String = l.chars().filter(|c| c.is_ascii_alphabetic() || *c == '*').collect();
            out.last_mut().unwrap().1.push_str(&seq);
        }
    }
    out.retain(|(_, s)| !s.is_empty());
    out
}

/// True when a sequence looks like DNA/RNA (≥ 90 % ACGTUN).
pub fn looks_like_dna(s: &str) -> bool {
    let n = s.len().max(1);
    let nt = s.bytes().filter(|b| matches!(b.to_ascii_uppercase(), b'A' | b'C' | b'G' | b'T' | b'U' | b'N')).count();
    nt * 10 >= n * 9
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlnText {
    pub query: String,
    pub mid: String,
    pub subject: String,
}

impl Aln {
    pub fn text(&self) -> AlnText {
        AlnText {
            query: String::from_utf8_lossy(&self.q_row).into_owned(),
            mid: String::from_utf8_lossy(&self.mid).into_owned(),
            subject: String::from_utf8_lossy(&self.s_row).into_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_protein_scores_like_blast() {
        let p = encode_protein(b"MKTAYIAKQRQISFVKSHFSRQLEERLGLIEVQAPILSRVGDGTQDNLSGAEKAVQVKVKALPDAQFEVVHSLAKWKRQTLGQHDFSAGEGLYTHMKALRPDEDRLSPLHSVYVDQWDWERVMGDGERQFSTLKSTVEAIWAGIKATEAAVSEEFGLAPFLPDQIHFVHSQELLSRYPDLDAKGRERAIAKDLGAVFLVGIGGKLSDGHRHDVRAPDYDDWUAKGKSRSLLVRLSSELYAFEFGFQHQILGGHPSAEQ");
        let db = ProteinDb::build(vec![(7, String::from_utf8(p.iter().map(|&c| AA[c as usize]).collect()).unwrap())]);
        let hits = search_protein(&p, &[&db], 10.0, 5);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].aln.identities, p.len());
        assert!(hits[0].evalue < 1e-100);
    }

    #[test]
    fn dna_hit_on_reverse_strand() {
        let genome = b"TTGACAGCTAGCTCAGTCCTAGGTATAATGCTAGCATGCATCGATCGTAGCTAGCTGACTGATCGATCGATGCATGCTAGCTAGGGCCCATATATCGCGATCGACTGACTAGCTTTT";
        let q = &genome[20..90];
        let rc = revcomp_codes(&encode_dna(q));
        let hits = search_dna(&rc, &[vec![encode_dna(genome)]], 10.0, 5);
        assert_eq!(hits[0].strand, -1);
        assert_eq!((hits[0].aln.s_start, hits[0].aln.s_end), (20, 90));
        assert_eq!((hits[0].aln.q_start, hits[0].aln.q_end), (0, 70));
    }

    #[test]
    fn gaps_are_aligned() {
        let a = encode_protein(b"MSTNPKPQRKTKRNTNRRPQDVKFPGGGQIVGGVYLLPRRGPRLGVRATRKTSERSQPRGRRQPIPKARRPEGRTWAQPGYPWPLYGNEGCGWAGWLLSPRGSRPSWGPTDPRRRSRNLGKVIDTLTCGFADLMGYIPLVGAPLGGAARALAHGVRVLEDGVNYATGNLPGCSFSIFLLALLSCLTVPASA");
        let mut b = a.clone();
        b.drain(60..63); // a 3-residue deletion
        let db = ProteinDb::build(vec![(1, String::from_utf8(b.iter().map(|&c| AA[c as usize]).collect()).unwrap())]);
        let h = &search_protein(&a, &[&db], 10.0, 5)[0];
        assert_eq!(h.aln.gaps, 3);
        assert_eq!(h.aln.identities, b.len());
    }
}
