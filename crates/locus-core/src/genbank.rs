//! GenBank flat file parser. Reads every record of a multi-record file.

use crate::feature_table::{FeatureTableParser, RawFeature};
use crate::model::Record;

pub struct ParsedRecord {
    pub record: Record,
    pub features: Vec<RawFeature>,
}

#[derive(PartialEq)]
enum State {
    Header,
    Features,
    Origin,
    Other,
}

pub fn parse_genbank(text: &str, warnings: &mut Vec<String>) -> Vec<ParsedRecord> {
    let mut out = Vec::new();
    let mut rec = Record::default();
    let mut ft = FeatureTableParser::new();
    let mut state = State::Other;
    let mut in_record = false;
    let mut last_key = String::new();
    let mut has_contig = false;

    let finish = |rec: &mut Record,
                  ft: &mut FeatureTableParser,
                  has_contig: bool,
                  warnings: &mut Vec<String>,
                  out: &mut Vec<ParsedRecord>| {
        ft.finish();
        let mut r = std::mem::take(rec);
        let mut t = std::mem::take(ft);
        let label = if r.name.is_empty() {
            format!("record {}", out.len() + 1)
        } else {
            r.name.clone()
        };
        for w in t.warnings.drain(..) {
            warnings.push(format!("{}: {}", label, w));
        }
        let seq_len = r.sequence.len() as u64;
        if seq_len > 0 {
            if r.length != 0 && r.length != seq_len {
                warnings.push(format!(
                    "{}: l'intestazione indica {} bp ma la sequenza ne ha {}",
                    label, r.length, seq_len
                ));
            }
            r.length = seq_len;
        } else if has_contig {
            warnings.push(format!(
                "{}: nessuna sequenza nel file (record CONTIG), solo annotazioni",
                label
            ));
        } else if r.length > 0 {
            warnings.push(format!("{}: nessuna sequenza nel file", label));
        }
        if r.length == 0 {
            r.length = t
                .features
                .iter()
                .map(|f| f.location.max_end())
                .max()
                .unwrap_or(0);
        }
        out.push(ParsedRecord {
            record: r,
            features: t.features,
        });
    };

    for (i, line) in text.lines().enumerate() {
        let line_no = i + 1;
        if line.starts_with("//") {
            if in_record {
                finish(&mut rec, &mut ft, has_contig, warnings, &mut out);
            }
            in_record = false;
            has_contig = false;
            state = State::Other;
            continue;
        }
        if line.starts_with("LOCUS") {
            if in_record {
                warnings.push(format!(
                    "riga {}: nuovo LOCUS senza '//' a chiudere il record precedente",
                    line_no
                ));
                finish(&mut rec, &mut ft, has_contig, warnings, &mut out);
            }
            in_record = true;
            has_contig = false;
            parse_locus_line(line, &mut rec);
            state = State::Header;
            last_key = "LOCUS".into();
            continue;
        }
        if !in_record {
            continue;
        }
        let first = line.as_bytes().first().copied().unwrap_or(b' ');
        if state == State::Origin {
            if first != b' ' && !first.is_ascii_digit() && !line.trim().is_empty() {
                // unexpected keyword after ORIGIN; treat as header keyword
                state = State::Other;
            } else {
                rec.sequence.extend(
                    line.bytes()
                        .filter(|b| b.is_ascii_alphabetic())
                        .map(|b| b.to_ascii_uppercase()),
                );
                continue;
            }
        }
        if state == State::Features {
            if first == b' ' || line.is_empty() {
                ft.push_line(line, line_no);
                continue;
            }
            ft.finish();
            state = State::Other;
        }
        // Header-style line
        if first != b' ' {
            let key_end = line.find(' ').unwrap_or(line.len());
            let key = &line[..key_end];
            let value = line[key_end..].trim();
            last_key = key.to_string();
            match key {
                "FEATURES" => state = State::Features,
                "ORIGIN" => state = State::Origin,
                "CONTIG" => {
                    has_contig = true;
                    state = State::Other;
                }
                "DEFINITION" => {
                    rec.definition = value.to_string();
                    state = State::Header;
                }
                "ACCESSION" => {
                    rec.accession = value.split_whitespace().next().unwrap_or("").to_string();
                    state = State::Header;
                }
                "VERSION" => {
                    rec.version = value.split_whitespace().next().unwrap_or("").to_string();
                    state = State::Header;
                }
                _ => state = State::Header,
            }
        } else if state == State::Header {
            let t = line.trim_start();
            if let Some(org) = t.strip_prefix("ORGANISM") {
                rec.organism = org.trim().to_string();
                last_key = "ORGANISM".into();
            } else if line.starts_with("            ") {
                // continuation of last keyword
                if last_key == "DEFINITION" {
                    rec.definition.push(' ');
                    rec.definition.push_str(t);
                }
            } else {
                // other sub-keyword (AUTHORS, TITLE, ...)
                last_key = t.split_whitespace().next().unwrap_or("").to_string();
            }
        }
    }
    if in_record {
        warnings.push("il file termina senza '//' dopo l'ultimo record".into());
        finish(&mut rec, &mut ft, has_contig, warnings, &mut out);
    }
    for p in &mut out {
        if p.record.definition.ends_with('.') {
            p.record.definition.pop();
        }
    }
    out
}

fn parse_locus_line(line: &str, rec: &mut Record) {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    rec.name = tokens.get(1).map(|s| s.to_string()).unwrap_or_default();
    if let Some(i) = tokens
        .iter()
        .position(|t| t.eq_ignore_ascii_case("bp") || t.eq_ignore_ascii_case("aa"))
    {
        // When name and length are glued together ("NZ_ABC0100000011234567 bp")
        // the length cannot be recovered here: it is taken from the sequence.
        if i >= 3 {
            rec.length = tokens[i - 1].parse().unwrap_or(0);
        }
        if let Some(m) = tokens.get(i + 1) {
            rec.molecule = m.to_string();
        }
    } else if let Some(t) = tokens.iter().find(|t| t.ends_with("bp")) {
        rec.length = t.trim_end_matches("bp").parse().unwrap_or(0);
    }
    rec.circular = tokens.iter().any(|t| t.eq_ignore_ascii_case("circular"));
}

#[cfg(test)]
mod tests {
    use super::*;

    const TWO_RECORDS: &str = "\
LOCUS       contig_1                 120 bp    DNA     linear   BCT 01-JAN-2024
DEFINITION  Test organism contig 1, whole genome shotgun
            sequence.
ACCESSION   CTG000001
VERSION     CTG000001.1
SOURCE      Testus bacterium
  ORGANISM  Testus bacterium
            Bacteria; Testota.
FEATURES             Location/Qualifiers
     source          1..120
                     /organism=\"Testus bacterium\"
     gene            10..60
                     /gene=\"abcA\"
                     /locus_tag=\"T_0001\"
     CDS             10..60
                     /gene=\"abcA\"
                     /locus_tag=\"T_0001\"
                     /product=\"ABC transporter\"
ORIGIN
        1 atgaaacgca ttagcaccac cattaccacc accggtaacg gtgcgggtta gaaaaaaaaa
       61 atgaaacgca ttagcaccac cattaccacc accggtaacg gtgcgggtta gaaaaaaaaa
//
LOCUS       contig_2                  60 bp    DNA     circular BCT 01-JAN-2024
DEFINITION  Test plasmid.
ACCESSION   CTG000002
FEATURES             Location/Qualifiers
     CDS             complement(join(50..60,1..20))
                     /locus_tag=\"T_0002\"
ORIGIN
        1 atgaaacgca ttagcaccac cattaccacc accggtaacg gtgcgggtta gaaaaaaaaa
//
";

    #[test]
    fn reads_all_records() {
        let mut w = Vec::new();
        let recs = parse_genbank(TWO_RECORDS, &mut w);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(recs.len(), 2);
        let r1 = &recs[0].record;
        assert_eq!(r1.name, "contig_1");
        assert_eq!(r1.length, 120);
        assert_eq!(r1.sequence.len(), 120);
        assert_eq!(&r1.sequence[..6], b"ATGAAA");
        assert_eq!(
            r1.definition,
            "Test organism contig 1, whole genome shotgun sequence"
        );
        assert_eq!(r1.accession, "CTG000001");
        assert_eq!(r1.version, "CTG000001.1");
        assert_eq!(r1.organism, "Testus bacterium");
        assert_eq!(recs[0].features.len(), 3);
        let r2 = &recs[1].record;
        assert!(r2.circular);
        assert_eq!(recs[1].features[0].location.spans.len(), 2);
    }

    #[test]
    fn crlf_and_missing_terminator() {
        let text = TWO_RECORDS.replace('\n', "\r\n");
        let text = text.trim_end().trim_end_matches("//");
        let mut w = Vec::new();
        let recs = parse_genbank(text, &mut w);
        assert_eq!(recs.len(), 2);
        assert_eq!(recs[1].record.sequence.len(), 60);
        assert_eq!(w.len(), 1);
    }

    #[test]
    fn contig_record_without_sequence() {
        let text = "\
LOCUS       SCAFF1     5000 bp    DNA     linear   CON 01-JAN-2024
FEATURES             Location/Qualifiers
     gene            100..400
                     /locus_tag=\"S_1\"
CONTIG      join(ABC01000001.1:1..5000)
//
";
        let mut w = Vec::new();
        let recs = parse_genbank(text, &mut w);
        assert_eq!(recs[0].record.length, 5000);
        assert!(recs[0].record.sequence.is_empty());
        assert_eq!(recs[0].features.len(), 1);
        assert_eq!(w.len(), 1);
    }
}
