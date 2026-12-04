//! Text search over feature qualifiers and record names.

use crate::model::Genome;

/// Fields searched, with a weight: identifiers first, descriptions last.
const FIELDS: &[(&str, u32)] = &[
    ("gene", 10),
    ("locus_tag", 10),
    ("old_locus_tag", 9),
    ("Name", 10),
    ("ID", 8),
    ("gene_synonym", 8),
    ("protein_id", 8),
    ("label", 7),
    ("standard_name", 7),
    ("product", 5),
    ("EC_number", 5),
    ("db_xref", 4),
    ("Dbxref", 4),
    ("function", 3),
    ("note", 2),
    ("inference", 1),
];

pub struct SearchIndex {
    /// Per feature: (field index, lowercase value).
    entries: Vec<Vec<(u8, String)>>,
    records: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub feature: Option<u32>,
    pub record: u32,
    pub score: u32,
    pub field: String,
    pub text: String,
}

impl SearchIndex {
    pub fn build(g: &Genome) -> Self {
        let entries = g
            .features
            .iter()
            .map(|f| {
                let mut v = Vec::new();
                for (k, val) in &f.qualifiers {
                    if let Some(fi) = FIELDS.iter().position(|(n, _)| n == k) {
                        v.push((fi as u8, val.to_lowercase()));
                    }
                }
                v
            })
            .collect();
        let records = g.records.iter().map(|r| r.name.to_lowercase()).collect();
        SearchIndex { entries, records }
    }

    pub fn search(&self, g: &Genome, query: &str, limit: usize) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let terms: Vec<&str> = q.split_whitespace().collect();
        let mut hits = Vec::new();

        for (ri, name) in self.records.iter().enumerate() {
            let r = &g.records[ri];
            let acc = r.accession.to_lowercase();
            let score = if *name == q || acc == q {
                1000
            } else if name.starts_with(&q) || acc.starts_with(&q) {
                600
            } else if name.contains(&q) || acc.contains(&q) {
                300
            } else {
                0
            };
            if score > 0 {
                hits.push(Hit {
                    feature: None,
                    record: ri as u32,
                    score,
                    field: "record".into(),
                    text: r.name.clone(),
                });
            }
        }

        for (fid, entries) in self.entries.iter().enumerate() {
            if entries.is_empty() {
                continue;
            }
            let mut total = 0u32;
            let mut best: Option<(u32, u8)> = None;
            let mut all = true;
            for t in &terms {
                let mut term_best = 0u32;
                let mut term_field = 0u8;
                for (fi, val) in entries {
                    let w = FIELDS[*fi as usize].1;
                    let s = if val == t {
                        w * 100
                    } else if val.starts_with(t) {
                        w * 60
                    } else if word_starts_with(val, t) {
                        w * 40
                    } else if val.contains(t) {
                        w * 20
                    } else {
                        0
                    };
                    if s > term_best {
                        term_best = s;
                        term_field = *fi;
                    }
                }
                if term_best == 0 {
                    all = false;
                    break;
                }
                total += term_best;
                if best.map(|b| term_best > b.0).unwrap_or(true) {
                    best = Some((term_best, term_field));
                }
            }
            if !all {
                continue;
            }
            let f = &g.features[fid];
            // prefer genes/CDS over their duplicates, and shorter descriptions
            let kind_bonus = match f.kind.as_str() {
                "CDS" | "rRNA" | "tRNA" | "ncRNA" | "tmRNA" => 3,
                "gene" if !f.has_child => 3,
                "gene" => 1,
                _ => 0,
            };
            let (_, field) = best.unwrap();
            let key = FIELDS[field as usize].0;
            hits.push(Hit {
                feature: Some(fid as u32),
                record: f.record,
                score: total + kind_bonus,
                field: key.to_string(),
                text: f.qualifier(key).unwrap_or("").to_string(),
            });
        }
        hits.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(a.record.cmp(&b.record))
                .then(a.feature.cmp(&b.feature))
        });
        hits.truncate(limit);
        hits
    }
}

fn word_starts_with(hay: &str, needle: &str) -> bool {
    hay.match_indices(needle).any(|(i, _)| {
        i == 0 || !hay.as_bytes()[i - 1].is_ascii_alphanumeric()
    })
}
