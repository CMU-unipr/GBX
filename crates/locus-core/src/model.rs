//! Core data model: a genome is a set of records (contigs / chromosomes),
//! each with an optional sequence and a list of annotated features.

use serde::Serialize;

/// Strand of a span or feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Strand {
    Forward,
    Reverse,
    Unknown,
}

impl Strand {
    pub fn as_i8(self) -> i8 {
        match self {
            Strand::Forward => 1,
            Strand::Reverse => -1,
            Strand::Unknown => 0,
        }
    }
    pub fn flip(self) -> Strand {
        match self {
            Strand::Forward => Strand::Reverse,
            Strand::Reverse => Strand::Forward,
            Strand::Unknown => Strand::Unknown,
        }
    }
}

/// A contiguous interval, 0-based half-open `[start, end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: u64,
    pub end: u64,
    pub strand: Strand,
}

impl Span {
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A feature location: one or more spans in biological (5'→3') order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Location {
    pub spans: Vec<Span>,
    /// Start is partial / unknown (`<` in GenBank).
    pub partial5: bool,
    /// End is partial / unknown (`>` in GenBank).
    pub partial3: bool,
    /// Some parts referenced another sequence and were skipped.
    pub has_remote: bool,
}

impl Location {
    pub fn min_start(&self) -> u64 {
        self.spans.iter().map(|s| s.start).min().unwrap_or(0)
    }
    pub fn max_end(&self) -> u64 {
        self.spans.iter().map(|s| s.end).max().unwrap_or(0)
    }
    /// Overall strand: the common strand of all spans, or Unknown when mixed.
    pub fn strand(&self) -> Strand {
        let mut it = self.spans.iter().map(|s| s.strand);
        let first = match it.next() {
            Some(s) => s,
            None => return Strand::Unknown,
        };
        if it.all(|s| s == first) {
            first
        } else {
            Strand::Unknown
        }
    }
    /// Total number of bases covered (sum of span lengths).
    pub fn spliced_len(&self) -> u64 {
        self.spans.iter().map(|s| s.len()).sum()
    }
    /// True when the spans, read in biological order, jump back across the
    /// origin of a circular molecule (e.g. `join(4000..4200,1..100)`).
    pub fn wraps_origin(&self) -> bool {
        if self.spans.len() < 2 {
            return false;
        }
        self.spans.windows(2).any(|w| match (w[0].strand, w[1].strand) {
            (Strand::Reverse, Strand::Reverse) => w[1].start > w[0].start,
            _ => w[1].start < w[0].start,
        })
    }
}

/// An annotated feature (gene, CDS, rRNA, ...).
#[derive(Debug, Clone)]
pub struct Feature {
    /// Index of the feature in `Genome::features`.
    pub id: u32,
    /// Index of the record the feature belongs to.
    pub record: u32,
    /// Feature key, e.g. `CDS`, `gene`, `rRNA`.
    pub kind: String,
    pub location: Location,
    /// Location as written in the source file.
    pub location_text: String,
    /// Qualifiers in file order (`/gene="dnaA"` → `("gene", "dnaA")`).
    pub qualifiers: Vec<(String, String)>,
    /// Display name, derived from qualifiers.
    pub name: String,
    /// True for gene features that have a CDS/RNA child with the same locus.
    pub has_child: bool,
}

impl Feature {
    pub fn qualifier(&self, key: &str) -> Option<&str> {
        self.qualifiers
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
    pub fn has_qualifier(&self, key: &str) -> bool {
        self.qualifiers.iter().any(|(k, _)| k == key)
    }
    pub fn is_pseudo(&self) -> bool {
        self.has_qualifier("pseudo") || self.has_qualifier("pseudogene")
    }
}

/// One sequence record (a contig, chromosome or plasmid).
#[derive(Debug, Clone, Default)]
pub struct Record {
    pub name: String,
    pub accession: String,
    pub version: String,
    pub definition: String,
    pub organism: String,
    pub molecule: String,
    pub circular: bool,
    /// Declared length (from the header) or the sequence length.
    pub length: u64,
    /// Uppercase sequence; may be empty for records without sequence.
    pub sequence: Vec<u8>,
    /// Ids of the features of this record (into `Genome::features`).
    pub features: Vec<u32>,
}

/// Input file format.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    GenBank,
    Embl,
    Fasta,
    Gff3,
}

/// A parsed genome file.
#[derive(Debug, Clone)]
pub struct Genome {
    pub name: String,
    pub path: String,
    pub format: Format,
    pub records: Vec<Record>,
    pub features: Vec<Feature>,
    pub warnings: Vec<String>,
}

/// Qualifiers used (in this order) to name a feature.
pub const NAME_QUALIFIERS: &[&str] = &[
    "gene",
    "locus_tag",
    "Name",
    "label",
    "standard_name",
    "ID",
    "product",
    "mobile_element_type",
    "rpt_family",
    "bound_moiety",
    "regulatory_class",
    "note",
];

pub fn derive_name(kind: &str, qualifiers: &[(String, String)]) -> String {
    for key in NAME_QUALIFIERS {
        if let Some((_, v)) = qualifiers.iter().find(|(k, _)| k == key) {
            let v = v.trim();
            if !v.is_empty() {
                let mut s: String = v.chars().take(60).collect();
                if v.chars().count() > 60 {
                    s.push('…');
                }
                return s;
            }
        }
    }
    kind.to_string()
}
