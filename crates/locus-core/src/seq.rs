//! Sequence utilities: reverse complement, translation, GC content.

use crate::model::{Location, Strand};

pub fn complement_base(b: u8) -> u8 {
    match b {
        b'A' => b'T',
        b'T' | b'U' => b'A',
        b'G' => b'C',
        b'C' => b'G',
        b'R' => b'Y',
        b'Y' => b'R',
        b'K' => b'M',
        b'M' => b'K',
        b'B' => b'V',
        b'V' => b'B',
        b'D' => b'H',
        b'H' => b'D',
        b'S' => b'S',
        b'W' => b'W',
        b'a' => b't',
        b't' | b'u' => b'a',
        b'g' => b'c',
        b'c' => b'g',
        _ => b'N',
    }
}

pub fn reverse_complement(seq: &[u8]) -> Vec<u8> {
    seq.iter().rev().map(|&b| complement_base(b)).collect()
}

/// Extract the (spliced) sequence of a location, 5'→3' on its strand.
pub fn extract(seq: &[u8], loc: &Location) -> Vec<u8> {
    let mut out = Vec::with_capacity(loc.spliced_len() as usize);
    for s in &loc.spans {
        let a = (s.start as usize).min(seq.len());
        let b = (s.end as usize).min(seq.len());
        if s.strand == Strand::Reverse {
            out.extend(reverse_complement(&seq[a..b]));
        } else {
            out.extend_from_slice(&seq[a..b]);
        }
    }
    out
}

/// NCBI genetic codes: (id, name, amino acids, start codons). Codon order is
/// TTT TTC TTA TTG TCT ... (bases ordered T, C, A, G).
pub const GENETIC_CODES: &[(u8, &str, &str, &[&str])] = &[
    (1, "Standard", "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG", &["TTG", "CTG", "ATG"]),
    (2, "Vertebrate mitochondrial", "FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIMMTTTTNNKKSS**VVVVAAAADDEEGGGG", &["ATT", "ATC", "ATA", "ATG", "GTG"]),
    (3, "Yeast mitochondrial", "FFLLSSSSYY**CCWWTTTTPPPPHHQQRRRRIIMMTTTTNNKKSSRRVVVVAAAADDEEGGGG", &["ATA", "ATG"]),
    (4, "Mold/protozoan mitochondrial, Mycoplasma", "FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG", &["TTA", "TTG", "CTG", "ATT", "ATC", "ATA", "ATG", "GTG"]),
    (5, "Invertebrate mitochondrial", "FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIMMTTTTNNKKSSSSVVVVAAAADDEEGGGG", &["TTG", "ATT", "ATC", "ATA", "ATG", "GTG"]),
    (6, "Ciliate nuclear", "FFLLSSSSYYQQCC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG", &["ATG"]),
    (11, "Bacterial, archaeal and plant plastid", "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG", &["TTG", "CTG", "ATT", "ATC", "ATA", "ATG", "GTG"]),
];

pub(crate) fn code(table: u8) -> &'static (u8, &'static str, &'static str, &'static [&'static str]) {
    GENETIC_CODES
        .iter()
        .find(|c| c.0 == table)
        .unwrap_or(&GENETIC_CODES[GENETIC_CODES.len() - 1])
}

fn base_index(b: u8) -> Option<usize> {
    match b.to_ascii_uppercase() {
        b'T' | b'U' => Some(0),
        b'C' => Some(1),
        b'A' => Some(2),
        b'G' => Some(3),
        _ => None,
    }
}

pub fn translate_codon(c: &[u8], table: u8) -> u8 {
    let aas = code(table).2.as_bytes();
    match (base_index(c[0]), base_index(c[1]), base_index(c[2])) {
        (Some(a), Some(b), Some(d)) => aas[a * 16 + b * 4 + d],
        _ => b'X',
    }
}

/// Translate a coding sequence. `first_is_start`: translate the first codon
/// as M when it is an alternative start codon of the table.
pub fn translate(seq: &[u8], table: u8, first_is_start: bool) -> Vec<u8> {
    let starts = code(table).3;
    let mut out = Vec::with_capacity(seq.len() / 3);
    for (i, c) in seq.chunks_exact(3).enumerate() {
        if i == 0 && first_is_start {
            let up = [c[0].to_ascii_uppercase(), c[1].to_ascii_uppercase(), c[2].to_ascii_uppercase()];
            if starts.iter().any(|s| s.as_bytes() == up) {
                out.push(b'M');
                continue;
            }
        }
        out.push(translate_codon(c, table));
    }
    out
}

/// GC fraction of each of `bins` equal windows over `seq[start..end]`.
/// Returns -1 for windows with no informative base.
pub fn gc_profile(seq: &[u8], start: usize, end: usize, bins: usize) -> (Vec<f32>, Vec<f32>) {
    let end = end.min(seq.len());
    let mut gc = vec![-1.0f32; bins];
    let mut skew = vec![0.0f32; bins];
    if start >= end || bins == 0 {
        return (gc, skew);
    }
    let len = end - start;
    for i in 0..bins {
        let a = start + len * i / bins;
        let b = (start + len * (i + 1) / bins).max(a + 1).min(end);
        let (mut g, mut c, mut at) = (0u32, 0u32, 0u32);
        for &x in &seq[a..b] {
            match x {
                b'G' | b'g' => g += 1,
                b'C' | b'c' => c += 1,
                b'A' | b'T' | b'a' | b't' => at += 1,
                _ => {}
            }
        }
        let n = g + c + at;
        if n > 0 {
            gc[i] = (g + c) as f32 / n as f32;
        }
        if g + c > 0 {
            skew[i] = (g as f32 - c as f32) / (g + c) as f32;
        }
    }
    (gc, skew)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::location::parse_location;

    #[test]
    fn revcomp() {
        assert_eq!(reverse_complement(b"ATGCN"), b"NGCAT");
    }

    #[test]
    fn translation_tables() {
        assert_eq!(translate(b"ATGAAATAG", 11, true), b"MK*");
        assert_eq!(translate(b"GTGAAATGA", 11, true), b"MK*");
        assert_eq!(translate(b"GTGAAATGA", 11, false), b"VK*");
        assert_eq!(translate(b"ATGTGA", 4, true), b"MW");
        assert_eq!(translate(b"ATGNNN", 1, true), b"MX");
    }

    #[test]
    fn extract_reverse_join() {
        let seq = b"AAAACCCCGGGGTTTT";
        let loc = parse_location("complement(join(1..4,13..16))").unwrap();
        // reverse strand, 3' part first: revcomp(TTTT) + revcomp(AAAA)
        assert_eq!(extract(seq, &loc), b"AAAATTTT");
    }

    #[test]
    fn gc() {
        let (gc, _) = gc_profile(b"GGGGAAAA", 0, 8, 2);
        assert_eq!(gc, vec![1.0, 0.0]);
    }
}
