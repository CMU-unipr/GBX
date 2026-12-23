//! Annotation editing (add, change, delete features) and GenBank output.

use crate::model::{derive_name, Feature, Genome, Location, Span, Strand};

/// Ids, record lists and gene/child links after any change.
fn rebuild(mut g: Genome) -> Genome {
    // keep features grouped by record, sorted by start inside each record
    let mut feats = std::mem::take(&mut g.features);
    feats.sort_by_key(|f| (f.record, f.location.min_start(), std::cmp::Reverse(f.location.max_end()), f.kind != "source", f.kind != "gene"));
    for r in &mut g.records {
        r.features.clear();
    }
    for (i, f) in feats.iter_mut().enumerate() {
        f.id = i as u32;
        f.has_child = false;
        f.name = derive_name(&f.kind, &f.qualifiers);
        g.records[f.record as usize].features.push(i as u32);
    }
    let mut start = 0;
    while start < feats.len() {
        let rec = feats[start].record;
        let end = feats[start..].iter().position(|f| f.record != rec).map(|p| start + p).unwrap_or(feats.len());
        crate::io::mark_gene_children(&mut feats[start..end]);
        start = end;
    }
    g.features = feats;
    g
}

fn simple_location(start: u64, end: u64, strand: i8) -> (Location, String) {
    let st = if strand < 0 { Strand::Reverse } else { Strand::Forward };
    let loc = Location { spans: vec![Span { start, end, strand: st }], partial5: false, partial3: false, has_remote: false };
    let text = if strand < 0 { format!("complement({}..{})", start + 1, end) } else { format!("{}..{}", start + 1, end) };
    (loc, text)
}

fn check_range(g: &Genome, record: usize, start: u64, end: u64) -> Result<(), String> {
    let r = g.records.get(record).ok_or("no such sequence")?;
    if end <= start || end > r.length {
        return Err(format!("the location must be inside the sequence (1..{}) and end after it starts", r.length));
    }
    Ok(())
}

fn clean_qualifiers(q: Vec<(String, String)>) -> Vec<(String, String)> {
    q.into_iter()
        .map(|(k, v)| (k.trim().trim_start_matches('/').to_string(), v.trim().replace('"', "'")))
        .filter(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
        .collect()
}

/// Add a feature; returns the new genome and the id of the feature.
pub fn add_feature(g: &Genome, record: usize, kind: &str, start: u64, end: u64, strand: i8, qualifiers: Vec<(String, String)>) -> Result<(Genome, u32), String> {
    check_range(g, record, start, end)?;
    let kind = kind.trim();
    if kind.is_empty() || !kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'' || c == '-') {
        return Err("invalid feature type".into());
    }
    let mut ng = g.clone();
    let (location, location_text) = simple_location(start, end, strand);
    let q = clean_qualifiers(qualifiers);
    let marker = (kind.to_string(), start, end, q.clone());
    ng.features.push(Feature { id: 0, record: record as u32, kind: kind.to_string(), location, location_text, name: String::new(), qualifiers: q, has_child: false });
    let ng = rebuild(ng);
    let id = ng
        .features
        .iter()
        .rev()
        .find(|f| f.kind == marker.0 && f.location.min_start() == marker.1 && f.location.max_end() == marker.2 && f.qualifiers == marker.3)
        .map(|f| f.id)
        .unwrap_or(0);
    Ok((ng, id))
}

/// Change a feature: type, simple location and/or qualifiers. Returns the new genome and the new id.
pub fn update_feature(g: &Genome, id: u32, kind: Option<&str>, range: Option<(u64, u64, i8)>, qualifiers: Option<Vec<(String, String)>>) -> Result<(Genome, u32), String> {
    let old = g.features.get(id as usize).ok_or("no such feature")?;
    let mut f = old.clone();
    if let Some(k) = kind {
        let k = k.trim();
        if k.is_empty() {
            return Err("invalid feature type".into());
        }
        f.kind = k.to_string();
    }
    if let Some((s, e, st)) = range {
        let same = s == old.location.min_start() && e == old.location.max_end() && st == old.location.strand().as_i8();
        if !same {
            if old.location.spans.len() > 1 {
                return Err("this feature has several parts (join): its location cannot be edited here; delete it and add a new one".into());
            }
            check_range(g, f.record as usize, s, e)?;
            let (loc, text) = simple_location(s, e, st);
            f.location = loc;
            f.location_text = text;
        }
    }
    if let Some(q) = qualifiers {
        f.qualifiers = clean_qualifiers(q);
    }
    // the stored translation no longer matches a changed CDS
    if f.location != old.location {
        f.qualifiers.retain(|(k, _)| k != "translation");
    }
    let mut ng = g.clone();
    ng.features[id as usize] = f.clone();
    let ng = rebuild(ng);
    let nid = ng
        .features
        .iter()
        .find(|x| x.kind == f.kind && x.location == f.location && x.qualifiers == f.qualifiers && x.record == f.record)
        .map(|x| x.id)
        .unwrap_or(0);
    Ok((ng, nid))
}

pub fn delete_feature(g: &Genome, id: u32) -> Result<Genome, String> {
    if id as usize >= g.features.len() {
        return Err("no such feature".into());
    }
    let mut ng = g.clone();
    ng.features.remove(id as usize);
    Ok(rebuild(ng))
}

// ---------- GenBank output ----------

fn wrap_location(out: &mut String, key: &str, loc: &str) {
    let mut line = format!("     {:<16}", key);
    let mut first = true;
    let mut rest = loc;
    while !rest.is_empty() {
        let room = 79 - 21;
        let take = if rest.len() <= room {
            rest.len()
        } else {
            // break after a comma when possible
            rest[..room].rfind(',').map(|p| p + 1).unwrap_or(room)
        };
        if !first {
            line = " ".repeat(21);
        }
        line.push_str(&rest[..take]);
        out.push_str(&line);
        out.push('\n');
        rest = &rest[take..];
        first = false;
    }
}

const UNQUOTED: &[&str] = &["codon_start", "transl_table", "number", "citation", "estimated_length", "rpt_type", "direction", "mod_base", "anticodon", "transl_except", "rpt_unit_range", "tag_peptide", "compare"];

fn wrap_qualifier(out: &mut String, key: &str, value: &str) {
    let text = if value.is_empty() {
        format!("/{}", key)
    } else if UNQUOTED.contains(&key) {
        format!("/{}={}", key, value)
    } else {
        // a quotation mark inside a value is written twice, as the format requires
        format!("/{}=\"{}\"", key, value.replace('"', "\"\""))
    };
    let room = 79 - 21;
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let mut end = (i + room).min(chars.len());
        if end < chars.len() {
            // prefer breaking at a space (not for sequences such as /translation)
            if let Some(p) = chars[i..end].iter().rposition(|&c| c == ' ') {
                if p > room / 2 && key != "translation" {
                    end = i + p + 1;
                }
            }
        }
        out.push_str(&" ".repeat(21));
        out.extend(chars[i..end].iter());
        out.push('\n');
        i = end;
    }
}

fn months(m: u32) -> &'static str {
    ["JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC"][(m.clamp(1, 12) - 1) as usize]
}

/// The whole genome as a GenBank flat file (all records).
pub fn genbank(g: &Genome, date: (u32, u32, u32)) -> String {
    let (y, m, d) = date;
    let mut out = String::new();
    for r in &g.records {
        let name: String = r.name.chars().filter(|c| !c.is_whitespace()).collect();
        let mol = if r.molecule.is_empty() { "DNA".to_string() } else { r.molecule.clone() };
        out.push_str(&format!(
            "LOCUS       {:<16} {:>11} bp    {:<6}  {:<8} BCT {:02}-{}-{}\n",
            name,
            r.length,
            mol,
            if r.circular { "circular" } else { "linear" },
            d,
            months(m),
            y
        ));
        out.push_str(&format!("DEFINITION  {}\n", if r.definition.is_empty() { "." } else { &r.definition }));
        let acc = if r.accession.is_empty() { name.clone() } else { r.accession.clone() };
        out.push_str(&format!("ACCESSION   {}\n", acc));
        if !r.version.is_empty() {
            out.push_str(&format!("VERSION     {}\n", r.version));
        }
        out.push_str("KEYWORDS    .\n");
        let org = if r.organism.is_empty() { "." } else { &r.organism };
        out.push_str(&format!("SOURCE      {}\n  ORGANISM  {}\n", org, org));
        out.push_str("COMMENT     Annotation edited with GBX - Genome Browser X.\n");
        out.push_str("FEATURES             Location/Qualifiers\n");
        for &fid in &r.features {
            let f = &g.features[fid as usize];
            let loc = if f.location_text.trim().is_empty() {
                simple_location(f.location.min_start(), f.location.max_end(), f.location.strand().as_i8()).1
            } else {
                f.location_text.split_whitespace().collect::<String>()
            };
            wrap_location(&mut out, &f.kind, &loc);
            for (k, v) in &f.qualifiers {
                wrap_qualifier(&mut out, k, v);
            }
        }
        if !r.sequence.is_empty() {
            out.push_str("ORIGIN\n");
            for (i, chunk) in r.sequence.chunks(60).enumerate() {
                out.push_str(&format!("{:>9}", i * 60 + 1));
                for block in chunk.chunks(10) {
                    out.push(' ');
                    out.push_str(&String::from_utf8_lossy(block).to_ascii_lowercase());
                }
                out.push('\n');
            }
        }
        out.push_str("//\n");
    }
    out
}

/// The annotation as GFF3, with the sequence in a ##FASTA section.
pub fn gff3(g: &Genome) -> String {
    fn esc(s: &str) -> String {
        let mut o = String::new();
        for c in s.chars() {
            match c {
                ';' | '=' | '&' | ',' | '%' | '\t' | '\n' | '\r' => o.push_str(&format!("%{:02X}", c as u32)),
                _ => o.push(c),
            }
        }
        o
    }
    let mut out = String::from("##gff-version 3\n");
    for r in &g.records {
        out.push_str(&format!("##sequence-region {} 1 {}\n", r.name, r.length));
    }
    for r in &g.records {
        for &fid in &r.features {
            let f = &g.features[fid as usize];
            if f.kind == "source" {
                continue;
            }
            let strand = match f.location.strand() {
                Strand::Forward => "+",
                Strand::Reverse => "-",
                Strand::Unknown => ".",
            };
            let mut attrs = vec![format!("ID={}_{}", f.kind, fid + 1)];
            if !f.name.is_empty() {
                attrs.push(format!("Name={}", esc(&f.name)));
            }
            for (k, v) in &f.qualifiers {
                if matches!(k.as_str(), "translation" | "ID" | "Name" | "Parent" | "codon_start") {
                    continue;
                }
                attrs.push(format!("{}={}", k, if v.is_empty() { "true".to_string() } else { esc(v) }));
            }
            let attrs = attrs.join(";");
            // a CDS in several parts is written one line per part, with the phase of each
            let mut done = f.qualifier("codon_start").and_then(|x| x.parse::<u64>().ok()).map_or(0, |x| (3 - (x.clamp(1, 3) - 1)) % 3);
            for s in &f.location.spans {
                let phase = if f.kind == "CDS" { ((3 - done % 3) % 3).to_string() } else { ".".to_string() };
                out.push_str(&format!("{}\tGBX\t{}\t{}\t{}\t.\t{}\t{}\t{}\n", r.name, f.kind, s.start + 1, s.end, strand, phase, attrs));
                done += s.end - s.start;
            }
        }
    }
    if g.records.iter().any(|r| !r.sequence.is_empty()) {
        out.push_str("##FASTA\n");
        for r in &g.records {
            out.push_str(&format!(">{}\n", r.name));
            for c in r.sequence.chunks(60) {
                out.push_str(std::str::from_utf8(c).unwrap_or(""));
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genbank_round_trip() {
        let path = format!("{}/../../testdata/small_multi.gbk", env!("CARGO_MANIFEST_DIR"));
        let g = crate::io::load_path(&path).unwrap();
        let (g2, id) = add_feature(&g, 0, "misc_feature", 100, 250, -1, vec![("note".into(), "test \"feature\"".into())]).unwrap();
        assert_eq!(g2.features.len(), g.features.len() + 1);
        assert_eq!(g2.features[id as usize].kind, "misc_feature");
        let text = genbank(&g2, (2026, 12, 4));
        let tmp = std::env::temp_dir().join("gbx_roundtrip.gbk");
        std::fs::write(&tmp, &text).unwrap();
        let g3 = crate::io::load_path(tmp.to_str().unwrap()).unwrap();
        assert_eq!(g3.records.len(), g.records.len());
        assert_eq!(g3.features.len(), g2.features.len());
        for (a, b) in g2.records.iter().zip(&g3.records) {
            assert_eq!(a.sequence, b.sequence);
            assert_eq!(a.length, b.length);
        }
        let f = g3.features.iter().find(|f| f.kind == "misc_feature" && f.location.min_start() == 100).unwrap();
        assert_eq!(f.location.max_end(), 250);
        assert_eq!(f.location.strand(), Strand::Reverse);
        assert_eq!(f.qualifier("note"), Some("test 'feature'"));
        // every original feature survives with the same location and qualifiers
        let key = |f: &Feature| (f.record, f.kind.clone(), f.location.min_start(), f.location.max_end(), f.qualifiers.clone());
        let mut a: Vec<_> = g2.features.iter().map(key).collect();
        let mut b: Vec<_> = g3.features.iter().map(key).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b);
        // update and delete
        let (g4, nid) = update_feature(&g3, f.id, None, Some((90, 250, -1)), Some(vec![("note".into(), "changed".into())])).unwrap();
        assert_eq!(g4.features[nid as usize].location.min_start(), 90);
        let g5 = delete_feature(&g4, nid).unwrap();
        assert_eq!(g5.features.len(), g4.features.len() - 1);
    }
}
