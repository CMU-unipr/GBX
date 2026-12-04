//! Parser for the INSDC feature table shared by GenBank and EMBL.
//! Lines are expected in GenBank column layout: key at column 6,
//! location / qualifiers from column 22 (EMBL `FT` lines are converted by
//! the caller by blanking the two-letter prefix).

use crate::location::parse_location;
use crate::model::Location;

#[derive(Debug, Clone)]
pub struct RawFeature {
    pub kind: String,
    pub location_text: String,
    pub location: Location,
    pub qualifiers: Vec<(String, String)>,
}

/// Qualifiers whose wrapped lines are joined without spaces.
const NO_SPACE_QUALIFIERS: &[&str] = &["translation", "protein_seq", "sequence"];

#[derive(Default)]
struct Pending {
    kind: String,
    location: String,
    quals: Vec<(String, String)>, // raw (unparsed) "key=value" with line breaks
    in_quals: bool,
    open_quote: bool,
    line_no: usize,
}

#[derive(Default)]
pub struct FeatureTableParser {
    cur: Option<Pending>,
    pub features: Vec<RawFeature>,
    pub warnings: Vec<String>,
}

fn count_quotes(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'"').count()
}

impl FeatureTableParser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed one line of the feature table (GenBank layout).
    pub fn push_line(&mut self, line: &str, line_no: usize) {
        let bytes = line.as_bytes();
        // New feature: key starts at column 6 (index 5) after 5 spaces.
        // Some writers use fewer leading spaces; accept 1..=8 leading spaces
        // followed by a key, when we are not inside an open quoted value.
        let lead = bytes.iter().take_while(|&&b| b == b' ').count();
        let inside_quote = self.cur.as_ref().map(|p| p.open_quote).unwrap_or(false);
        if !inside_quote && (1..=8).contains(&lead) && lead < bytes.len() && bytes[lead] != b'/' {
            let rest = &line[lead..];
            let key_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let key = &rest[..key_end];
            let loc = rest[key_end..].trim();
            self.finish();
            self.cur = Some(Pending {
                kind: key.to_string(),
                location: loc.to_string(),
                line_no,
                ..Default::default()
            });
            return;
        }
        let content = line.trim();
        let Some(p) = self.cur.as_mut() else {
            if !content.is_empty() {
                self.warnings
                    .push(format!("riga {}: testo nella tabella delle feature fuori da una feature", line_no));
            }
            return;
        };
        if content.is_empty() {
            return;
        }
        if !p.open_quote && content.starts_with('/') {
            p.in_quals = true;
            let q = content[1..].to_string();
            p.open_quote = count_quotes(&q) % 2 == 1;
            p.quals.push((q, String::new()));
            return;
        }
        if p.in_quals {
            if let Some((first, rest)) = p.quals.last_mut() {
                rest.push('\n');
                rest.push_str(content);
                let total = count_quotes(first) + count_quotes(rest);
                p.open_quote = total % 2 == 1;
            }
        } else {
            p.location.push_str(content);
        }
    }

    /// Close the feature being built (call at the end of the table).
    pub fn finish(&mut self) {
        let Some(p) = self.cur.take() else { return };
        let quals = p
            .quals
            .into_iter()
            .map(|(first, rest)| parse_qualifier(&first, &rest))
            .collect::<Vec<_>>();
        match parse_location(&p.location) {
            Ok(location) => {
                if location.spans.is_empty() {
                    self.warnings.push(format!(
                        "riga {}: {} '{}' non ha coordinate su questa sequenza, ignorata",
                        p.line_no, p.kind, p.location
                    ));
                    return;
                }
                self.features.push(RawFeature {
                    kind: p.kind,
                    location_text: p.location,
                    location,
                    qualifiers: quals,
                });
            }
            Err(e) => self.warnings.push(format!(
                "riga {}: {} con location illeggibile '{}' ignorata ({})",
                p.line_no, p.kind, p.location, e
            )),
        }
    }
}

/// `first` is the text after '/', `rest` the continuation lines (each
/// preceded by '\n').
fn parse_qualifier(first: &str, rest: &str) -> (String, String) {
    let (key, value_start) = match first.find('=') {
        Some(i) => (&first[..i], &first[i + 1..]),
        None => return (first.trim().to_string(), String::new()),
    };
    let key = key.trim().to_string();
    let joiner = if NO_SPACE_QUALIFIERS.contains(&key.as_str()) {
        ""
    } else {
        " "
    };
    let mut value = String::with_capacity(value_start.len() + rest.len());
    value.push_str(value_start);
    for part in rest.split('\n').filter(|s| !s.is_empty()) {
        if !value.is_empty() {
            value.push_str(joiner);
        }
        value.push_str(part);
    }
    let v = value.trim();
    let v = if v.len() >= 2 && v.starts_with('"') && v.ends_with('"') {
        &v[1..v.len() - 1]
    } else if let Some(stripped) = v.strip_prefix('"') {
        stripped // unterminated quote: be tolerant
    } else {
        v
    };
    (key, v.replace("\"\"", "\""))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(lines: &[&str]) -> FeatureTableParser {
        let mut p = FeatureTableParser::new();
        for (i, l) in lines.iter().enumerate() {
            p.push_line(l, i + 1);
        }
        p.finish();
        p
    }

    #[test]
    fn basic_feature_with_qualifiers() {
        let p = parse(&[
            "     gene            complement(<1..>120)",
            "                     /gene=\"abcD\"",
            "                     /locus_tag=\"ECO_0001\"",
            "     CDS             complement(join(1..60,",
            "                     70..120))",
            "                     /product=\"a very long product name that",
            "                     wraps on two lines\"",
            "                     /translation=\"MKVLAA",
            "                     QQRST\"",
            "                     /pseudo",
            "                     /note=\"he said \"\"hi\"\"\"",
            "                     /codon_start=1",
        ]);
        assert!(p.warnings.is_empty(), "{:?}", p.warnings);
        assert_eq!(p.features.len(), 2);
        let g = &p.features[0];
        assert_eq!(g.kind, "gene");
        assert!(g.location.partial5 && g.location.partial3);
        let c = &p.features[1];
        assert_eq!(c.location.spans.len(), 2);
        let q: std::collections::HashMap<_, _> = c.qualifiers.iter().cloned().collect();
        assert_eq!(q["product"], "a very long product name that wraps on two lines");
        assert_eq!(q["translation"], "MKVLAAQQRST");
        assert_eq!(q["pseudo"], "");
        assert_eq!(q["note"], "he said \"hi\"");
        assert_eq!(q["codon_start"], "1");
    }

    #[test]
    fn slash_inside_quoted_value_is_not_a_qualifier() {
        let p = parse(&[
            "     misc_feature    10..20",
            "                     /note=\"first line",
            "                     /looks like a qualifier but is text\"",
            "                     /gene=\"x\"",
        ]);
        let f = &p.features[0];
        assert_eq!(f.qualifiers.len(), 2);
        assert!(f.qualifiers[0].1.contains("/looks like"));
    }

    #[test]
    fn bad_location_is_reported() {
        let p = parse(&["     CDS             foo(1..2)", "     gene            1..5"]);
        assert_eq!(p.features.len(), 1);
        assert_eq!(p.warnings.len(), 1);
    }
}
