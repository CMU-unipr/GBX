//! Loading genome files: decompression, format detection, assembly of the
//! final [`Genome`].

use std::collections::HashMap;
use std::io::Read;

use crate::embl::parse_embl;
use crate::fasta::parse_fasta;
use crate::genbank::{parse_genbank, ParsedRecord};
use crate::gff::parse_gff3;
use crate::model::{derive_name, Feature, Format, Genome};

/// Maximum number of warnings kept (the rest are summarised).
const MAX_WARNINGS: usize = 200;

pub fn detect_format(text: &str, file_name: &str) -> Option<Format> {
    for line in text.lines().take(50) {
        let t = line.trim_start_matches('\u{feff}');
        if t.trim().is_empty() {
            continue;
        }
        if t.starts_with("LOCUS") {
            return Some(Format::GenBank);
        }
        if t.starts_with("ID   ") {
            return Some(Format::Embl);
        }
        if t.starts_with("##gff-version") {
            return Some(Format::Gff3);
        }
        if t.starts_with('>') {
            return Some(Format::Fasta);
        }
        if t.split('\t').count() == 9 {
            return Some(Format::Gff3);
        }
        if t.starts_with('#') {
            continue;
        }
        break;
    }
    let lower = file_name.to_lowercase();
    let lower = lower.trim_end_matches(".gz");
    let ext = lower.rsplit('.').next().unwrap_or("");
    match ext {
        "gb" | "gbk" | "gbff" | "genbank" | "gbf" => Some(Format::GenBank),
        "embl" | "emb" => Some(Format::Embl),
        "gff" | "gff3" => Some(Format::Gff3),
        "fa" | "fasta" | "fna" | "fas" | "ffn" | "faa" => Some(Format::Fasta),
        _ => None,
    }
}

fn maybe_decompress(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut out = Vec::new();
        flate2::read::MultiGzDecoder::new(&bytes[..])
            .read_to_end(&mut out)
            .map_err(|e| format!("impossibile decomprimere il file gzip: {}", e))?;
        Ok(out)
    } else {
        Ok(bytes)
    }
}

pub fn load_path(path: &str) -> Result<Genome, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("impossibile leggere '{}': {}", path, e))?;
    let name = std::path::Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    load_bytes(&name, path, bytes)
}

pub fn load_bytes(name: &str, path: &str, bytes: Vec<u8>) -> Result<Genome, String> {
    let bytes = maybe_decompress(bytes)?;
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    };
    let format = detect_format(&text, name)
        .ok_or_else(|| "formato non riconosciuto (attesi GenBank, EMBL, GFF3 o FASTA)".to_string())?;
    let mut warnings = Vec::new();
    let parsed: Vec<ParsedRecord> = match format {
        Format::GenBank => parse_genbank(&text, &mut warnings),
        Format::Embl => parse_embl(&text, &mut warnings),
        Format::Gff3 => parse_gff3(&text, &mut warnings),
        Format::Fasta => parse_fasta(&text)
            .into_iter()
            .map(|record| ParsedRecord {
                record,
                features: Vec::new(),
            })
            .collect(),
    };
    if parsed.is_empty() {
        return Err("nessun record trovato nel file".into());
    }
    Ok(build_genome(name, path, format, parsed, warnings))
}

pub fn build_genome(
    name: &str,
    path: &str,
    format: Format,
    parsed: Vec<ParsedRecord>,
    mut warnings: Vec<String>,
) -> Genome {
    let mut records = Vec::with_capacity(parsed.len());
    let mut features: Vec<Feature> = Vec::new();

    // Disambiguate duplicate record names.
    let mut seen: HashMap<String, usize> = HashMap::new();

    for (ri, p) in parsed.into_iter().enumerate() {
        let mut rec = p.record;
        let n = seen.entry(rec.name.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            warnings.push(format!(
                "nome di record duplicato '{}', rinominato '{}_{}'",
                rec.name, rec.name, n
            ));
            rec.name = format!("{}_{}", rec.name, n);
        }
        if rec.name.is_empty() {
            rec.name = format!("record_{}", ri + 1);
        }
        let first = features.len();
        for raw in p.features {
            let id = features.len() as u32;
            let name = derive_name(&raw.kind, &raw.qualifiers);
            features.push(Feature {
                id,
                record: ri as u32,
                kind: raw.kind,
                location: raw.location,
                location_text: raw.location_text,
                qualifiers: raw.qualifiers,
                name,
                has_child: false,
            });
            rec.features.push(id);
        }
        mark_gene_children(&mut features[first..]);
        records.push(rec);
    }

    if warnings.len() > MAX_WARNINGS {
        let extra = warnings.len() - MAX_WARNINGS;
        warnings.truncate(MAX_WARNINGS);
        warnings.push(format!("... e altri {} avvisi", extra));
    }

    Genome {
        name: name.to_string(),
        path: path.to_string(),
        format,
        records,
        features,
        warnings,
    }
}

/// A `gene` feature "has a child" when a CDS / RNA / other feature in the
/// same record shares its locus_tag (or gene name) and overlaps it. The
/// interface can then hide such genes to avoid drawing every gene twice.
fn mark_gene_children(feats: &mut [Feature]) {
    let mut by_key: HashMap<(u8, String), Vec<usize>> = HashMap::new();
    for (i, f) in feats.iter().enumerate() {
        if f.kind == "gene" {
            if let Some(t) = f.qualifier("locus_tag") {
                by_key.entry((0, t.to_string())).or_default().push(i);
            } else if let Some(g) = f.qualifier("gene") {
                by_key.entry((1, g.to_string())).or_default().push(i);
            }
        }
    }
    if by_key.is_empty() {
        return;
    }
    let mut marks = Vec::new();
    for f in feats.iter() {
        if f.kind == "gene" || f.kind == "source" {
            continue;
        }
        let key = if let Some(t) = f.qualifier("locus_tag") {
            (0, t.to_string())
        } else if let Some(g) = f.qualifier("gene") {
            (1, g.to_string())
        } else {
            continue;
        };
        if let Some(genes) = by_key.get(&key) {
            let (s, e) = (f.location.min_start(), f.location.max_end());
            for &gi in genes {
                let g = &feats[gi];
                if g.location.min_start() < e && g.location.max_end() > s
                    || g.location.wraps_origin()
                    || f.location.wraps_origin()
                {
                    marks.push(gi);
                }
            }
        }
    }
    for gi in marks {
        feats[gi].has_child = true;
    }
}
