//! EMBL flat file parser (multi-record).

use crate::feature_table::FeatureTableParser;
use crate::genbank::ParsedRecord;
use crate::model::Record;

pub fn parse_embl(text: &str, warnings: &mut Vec<String>) -> Vec<ParsedRecord> {
    let mut out = Vec::new();
    let mut rec = Record::default();
    let mut ft = FeatureTableParser::new();
    let mut in_record = false;
    let mut in_seq = false;

    let finish = |rec: &mut Record, ft: &mut FeatureTableParser, out: &mut Vec<ParsedRecord>, warnings: &mut Vec<String>| {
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
        if !r.sequence.is_empty() {
            r.length = r.sequence.len() as u64;
        } else {
            warnings.push(format!("{}: nessuna sequenza nel file", label));
        }
        if r.length == 0 {
            r.length = t.features.iter().map(|f| f.location.max_end()).max().unwrap_or(0);
        }
        if r.definition.ends_with('.') {
            r.definition.pop();
        }
        out.push(ParsedRecord { record: r, features: t.features });
    };

    for (i, line) in text.lines().enumerate() {
        let line_no = i + 1;
        if line.starts_with("//") {
            if in_record {
                finish(&mut rec, &mut ft, &mut out, warnings);
            }
            in_record = false;
            in_seq = false;
            continue;
        }
        let code = line.get(..2).unwrap_or("");
        let value = line.get(5..).unwrap_or("").trim();
        if code == "ID" {
            if in_record {
                finish(&mut rec, &mut ft, &mut out, warnings);
            }
            in_record = true;
            in_seq = false;
            parse_id_line(value, &mut rec);
            continue;
        }
        if !in_record {
            continue;
        }
        if in_seq {
            if line.starts_with(' ') {
                rec.sequence.extend(
                    line.bytes()
                        .filter(|b| b.is_ascii_alphabetic())
                        .map(|b| b.to_ascii_uppercase()),
                );
                continue;
            }
            in_seq = false;
        }
        match code {
            "AC" => {
                if rec.accession.is_empty() {
                    rec.accession = value.split(';').next().unwrap_or("").trim().to_string();
                }
            }
            "SV" => rec.version = value.to_string(),
            "DE" => {
                if !rec.definition.is_empty() {
                    rec.definition.push(' ');
                }
                rec.definition.push_str(value);
            }
            "OS" => {
                if rec.organism.is_empty() {
                    rec.organism = value.to_string();
                }
            }
            "FT" => {
                let converted = format!("  {}", &line[2..]);
                ft.push_line(&converted, line_no);
            }
            "SQ" => {
                ft.finish();
                in_seq = true;
            }
            _ => {}
        }
    }
    if in_record {
        warnings.push("il file termina senza '//' dopo l'ultimo record".into());
        finish(&mut rec, &mut ft, &mut out, warnings);
    }
    out
}

fn parse_id_line(value: &str, rec: &mut Record) {
    let parts: Vec<&str> = value.split(';').map(|s| s.trim()).collect();
    rec.name = parts
        .first()
        .and_then(|p| p.split_whitespace().next())
        .unwrap_or("")
        .to_string();
    rec.circular = parts.iter().any(|p| p.eq_ignore_ascii_case("circular"));
    for p in &parts {
        let p = p.trim_end_matches('.');
        if let Some(n) = p.strip_suffix(" BP").or_else(|| p.strip_suffix(" bp")) {
            rec.length = n.trim().parse().unwrap_or(0);
        }
    }
    if let Some(m) = parts.get(3) {
        rec.molecule = m.to_string();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_embl() {
        let text = "\
ID   X56734; SV 1; linear; mRNA; STD; PLN; 30 BP.
XX
AC   X56734; S46826;
XX
DE   Trifolium repens mRNA for
DE   non-cyanogenic beta-glucosidase.
OS   Trifolium repens (white clover)
FH   Key             Location/Qualifiers
FT   source          1..30
FT                   /organism=\"Trifolium repens\"
FT   CDS             complement(3..26)
FT                   /product=\"beta-glucosidase\"
FT                   /gene=\"lin2\"
SQ   Sequence 30 BP; 8 A; 7 C; 8 G; 7 T; 0 other;
     aaacaaacca aatatggatt ttattgtagc        30
//
";
        let mut w = Vec::new();
        let recs = parse_embl(text, &mut w);
        assert!(w.is_empty(), "{:?}", w);
        assert_eq!(recs.len(), 1);
        let r = &recs[0].record;
        assert_eq!(r.name, "X56734");
        assert_eq!(r.length, 30);
        assert_eq!(r.accession, "X56734");
        assert_eq!(r.definition, "Trifolium repens mRNA for non-cyanogenic beta-glucosidase");
        assert_eq!(recs[0].features.len(), 2);
        assert_eq!(recs[0].features[1].location.spans[0].start, 2);
    }
}
