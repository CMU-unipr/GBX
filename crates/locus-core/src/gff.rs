//! GFF3 parser, with optional embedded `##FASTA` section.
//! Lines sharing the same `ID` and type (e.g. a CDS split over exons) are
//! merged into one multi-span feature.

use std::collections::HashMap;

use crate::fasta::parse_fasta;
use crate::feature_table::RawFeature;
use crate::genbank::ParsedRecord;
use crate::model::{Location, Record, Span, Strand};

fn unescape(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn parse_gff3(text: &str, warnings: &mut Vec<String>) -> Vec<ParsedRecord> {
    let mut order: Vec<String> = Vec::new();
    let mut records: HashMap<String, (Record, Vec<RawFeature>)> = HashMap::new();
    // (seqid, type, ID) -> index in that record's features
    let mut merge: HashMap<(String, String, String), usize> = HashMap::new();
    let mut fasta_start: Option<usize> = None;

    let ensure = |id: &str, order: &mut Vec<String>, records: &mut HashMap<String, (Record, Vec<RawFeature>)>| {
        if !records.contains_key(id) {
            order.push(id.to_string());
            records.insert(
                id.to_string(),
                (
                    Record {
                        name: id.to_string(),
                        accession: id.to_string(),
                        ..Default::default()
                    },
                    Vec::new(),
                ),
            );
        }
    };

    let mut offset = 0usize;
    for (i, raw_line) in text.split_inclusive('\n').enumerate() {
        let line_start = offset;
        offset += raw_line.len();
        let line = raw_line.trim_end_matches(['\n', '\r']);
        let line_no = i + 1;
        if line.starts_with("##FASTA") {
            fasta_start = Some(offset);
            break;
        }
        if line.starts_with('>') {
            fasta_start = Some(line_start);
            break;
        }
        if let Some(rest) = line.strip_prefix("##sequence-region") {
            let t: Vec<&str> = rest.split_whitespace().collect();
            if t.len() >= 3 {
                ensure(t[0], &mut order, &mut records);
                if let Some((r, _)) = records.get_mut(t[0]) {
                    r.length = t[2].parse().unwrap_or(0);
                }
            }
            continue;
        }
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() < 9 {
            warnings.push(format!("riga {}: attese 9 colonne separate da tabulazione", line_no));
            continue;
        }
        let seqid = unescape(cols[0]);
        let kind = cols[2].to_string();
        let (Ok(start), Ok(end)) = (cols[3].parse::<u64>(), cols[4].parse::<u64>()) else {
            warnings.push(format!("riga {}: inizio o fine non validi", line_no));
            continue;
        };
        let strand = match cols[6] {
            "+" => Strand::Forward,
            "-" => Strand::Reverse,
            _ => Strand::Unknown,
        };
        let mut quals: Vec<(String, String)> = Vec::new();
        for attr in cols[8].split(';') {
            let attr = attr.trim();
            if attr.is_empty() {
                continue;
            }
            match attr.split_once('=') {
                Some((k, v)) => quals.push((unescape(k), unescape(v))),
                None => quals.push((unescape(attr), String::new())),
            }
        }
        if cols[1] != "." {
            quals.push(("source".into(), cols[1].to_string()));
        }
        if cols[5] != "." {
            quals.push(("score".into(), cols[5].to_string()));
        }
        if cols[7] != "." {
            quals.push(("phase".into(), cols[7].to_string()));
        }
        let (lo, hi) = if start <= end { (start, end) } else { (end, start) };
        let span = Span {
            start: lo.saturating_sub(1),
            end: hi,
            strand,
        };
        ensure(&seqid, &mut order, &mut records);
        let (_, feats) = records.get_mut(&seqid).unwrap();
        let id = quals.iter().find(|(k, _)| k == "ID").map(|(_, v)| v.clone());
        if let Some(id) = &id {
            let key = (seqid.clone(), kind.clone(), id.clone());
            if let Some(&idx) = merge.get(&key) {
                let f: &mut RawFeature = &mut feats[idx];
                f.location.spans.push(span);
                f.location_text.push_str(&format!(",{}..{}", lo, hi));
                continue;
            }
            merge.insert(key, feats.len());
        }
        feats.push(RawFeature {
            kind,
            location_text: format!("{}..{}", lo, hi),
            location: Location {
                spans: vec![span],
                ..Default::default()
            },
            qualifiers: quals,
        });
    }

    // Put spans of merged features in biological order.
    for (_, feats) in records.values_mut() {
        for f in feats.iter_mut() {
            if f.location.spans.len() > 1 {
                let rev = f.location.strand() == Strand::Reverse;
                f.location.spans.sort_by_key(|s| s.start);
                if rev {
                    f.location.spans.reverse();
                }
                let parts: Vec<String> = f
                    .location
                    .spans
                    .iter()
                    .map(|s| format!("{}..{}", s.start + 1, s.end))
                    .collect();
                f.location_text = if rev {
                    format!("complement(join({}))", parts.iter().rev().cloned().collect::<Vec<_>>().join(","))
                } else {
                    format!("join({})", parts.join(","))
                };
            } else if f.location.strand() == Strand::Reverse {
                f.location_text = format!("complement({})", f.location_text);
            }
        }
    }

    if let Some(off) = fasta_start {
        for fr in parse_fasta(&text[off..]) {
            ensure(&fr.name, &mut order, &mut records);
            let (r, _) = records.get_mut(&fr.name).unwrap();
            r.sequence = fr.sequence;
            r.definition = fr.definition;
        }
    }

    order
        .into_iter()
        .filter_map(|id| records.remove(&id))
        .map(|(mut r, features)| {
            if !r.sequence.is_empty() {
                r.length = r.sequence.len() as u64;
            } else if r.length == 0 {
                r.length = features.iter().map(|f| f.location.max_end()).max().unwrap_or(0);
            }
            ParsedRecord { record: r, features }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gff_with_fasta_and_split_cds() {
        let text = "##gff-version 3\n\
##sequence-region chr1 1 40\n\
chr1\tref\tgene\t5\t30\t.\t-\t.\tID=g1;Name=abc%3B1\n\
chr1\tref\tCDS\t5\t10\t.\t-\t0\tID=cds1;Parent=g1\n\
chr1\tref\tCDS\t20\t30\t.\t-\t0\tID=cds1;Parent=g1\n\
##FASTA\n\
>chr1\n\
ACGTACGTACGTACGTACGTACGTACGTACGTACGTACGT\n";
        let mut w = Vec::new();
        let recs = parse_gff3(text, &mut w);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(recs.len(), 1);
        let r = &recs[0];
        assert_eq!(r.record.length, 40);
        assert_eq!(r.features.len(), 2);
        assert_eq!(r.features[0].qualifiers[1], ("Name".into(), "abc;1".into()));
        let cds = &r.features[1];
        assert_eq!(cds.location.spans.len(), 2);
        assert_eq!(cds.location.spans[0].start, 19); // reverse: 3' block first
        assert_eq!(cds.location_text, "complement(join(5..10,20..30))");
    }
}
