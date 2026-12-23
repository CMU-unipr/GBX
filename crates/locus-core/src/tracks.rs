//! User tracks loaded from text files: BED (intervals), bedGraph and WIG
//! (signal), VCF (variants, with their effect on genes).

use std::collections::HashMap;

use serde::Serialize;

use crate::bam::{feature_label, CountModel};
use crate::model::{Genome, Strand};
use crate::seq::{extract, translate_codon};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Interval {
    pub start: u64,
    pub end: u64,
    pub strand: i8,
    pub name: String,
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Variant {
    pub record: usize,
    /// 0-based position of the first reference base
    pub pos: u64,
    pub id: String,
    pub reference: String,
    pub alt: String,
    pub qual: Option<f64>,
    pub filter: String,
    /// read depth (INFO DP), when given
    pub depth: Option<f64>,
    /// allele frequency (INFO AF, or from the AD field of the first sample)
    pub freq: Option<f64>,
    /// "snv", "insertion", "deletion", "mnv", "complex"
    pub kind: &'static str,
    /// "synonymous", "missense", "nonsense", "stop lost", "start lost", "start changed", "frameshift",
    /// "in-frame insertion", "in-frame deletion", "upstream", "intergenic", "non-coding gene"
    pub effect: String,
    pub gene: Option<String>,
    pub gene_id: Option<u32>,
    /// protein change, e.g. "p.Gly12Asp", or distance for upstream variants
    pub change: String,
    /// codon change, e.g. "GGC>GAC"
    pub codon: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum TrackData {
    Intervals { items: Vec<Vec<Interval>> },
    Signal { items: Vec<Vec<(u64, u64, f64)>>, min: f64, max: f64 },
    Variants { items: Vec<Variant> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserTrack {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub format: String,
    pub data: TrackData,
    /// sequence names in the file that match no record
    pub unmatched: Vec<String>,
    pub warnings: Vec<String>,
}

fn strip_version(s: &str) -> &str {
    match s.rfind('.') {
        Some(i) if i > 0 && s[i + 1..].chars().all(|c| c.is_ascii_digit()) => &s[..i],
        _ => s,
    }
}

/// Map sequence names used in a file to genome records (name, accession or version, case-insensitive).
pub struct NameMap(HashMap<String, usize>);

impl NameMap {
    pub fn new(g: &Genome) -> NameMap {
        let mut m = HashMap::new();
        for (i, r) in g.records.iter().enumerate() {
            for k in [&r.name, &r.accession, &r.version] {
                if !k.is_empty() {
                    m.entry(k.to_lowercase()).or_insert(i);
                    m.entry(strip_version(k).to_lowercase()).or_insert(i);
                }
            }
        }
        // a genome with one record: "chr", "1" and similar map to it when nothing else does
        NameMap(m)
    }
    pub fn get(&self, name: &str, g: &Genome) -> Option<usize> {
        let k = name.to_lowercase();
        self.0.get(&k).or_else(|| self.0.get(strip_version(&k))).copied().or(if g.records.len() == 1 && (k == "chr" || k == "1" || k == "chromosome") { Some(0) } else { None })
    }
}

fn detect_format(path: &str, text: &str) -> &'static str {
    let lower = path.to_lowercase();
    let lower = lower.trim_end_matches(".gz");
    if lower.ends_with(".vcf") || text.starts_with("##fileformat=VCF") {
        "vcf"
    } else if lower.ends_with(".wig") || text.lines().take(20).any(|l| l.starts_with("fixedStep") || l.starts_with("variableStep")) {
        "wig"
    } else if lower.ends_with(".bedgraph") || lower.ends_with(".bdg") || text.lines().take(5).any(|l| l.contains("type=bedGraph")) {
        "bedgraph"
    } else {
        "bed"
    }
}

pub fn load(id: u32, path: &str, bytes: Vec<u8>, g: &Genome, model: &CountModel) -> Result<UserTrack, String> {
    let bytes = if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut out = Vec::new();
        use std::io::Read;
        flate2::read::MultiGzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e| format!("cannot decompress: {e}"))?;
        out
    } else {
        bytes
    };
    let text = String::from_utf8_lossy(&bytes).to_string();
    let fmt = detect_format(path, &text);
    let names = NameMap::new(g);
    let mut unmatched: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let nrec = g.records.len();
    let miss = |n: &str, unmatched: &mut Vec<String>| {
        if !unmatched.iter().any(|u| u == n) && unmatched.len() < 50 {
            unmatched.push(n.to_string());
        }
    };
    let data = match fmt {
        "vcf" => {
            let mut items = Vec::new();
            for (ln, line) in text.lines().enumerate() {
                if line.starts_with('#') || line.trim().is_empty() {
                    continue;
                }
                let c: Vec<&str> = line.split('\t').collect();
                if c.len() < 5 {
                    if warnings.len() < 20 {
                        warnings.push(format!("line {}: fewer than 5 columns", ln + 1));
                    }
                    continue;
                }
                let Some(ri) = names.get(c[0], g) else {
                    miss(c[0], &mut unmatched);
                    continue;
                };
                let Ok(pos1) = c[1].parse::<u64>() else { continue };
                let info = c.get(7).copied().unwrap_or("");
                // INFO values: one per ALT allele for AF, a single value for DP
                let info_list = |k: &str| -> Vec<Option<f64>> {
                    info.split(';')
                        .find_map(|kv| kv.strip_prefix(k).and_then(|v| v.strip_prefix('=')))
                        .map(|v| v.split(',').map(|x| x.parse::<f64>().ok()).collect())
                        .unwrap_or_default()
                };
                let af = info_list("AF");
                // FORMAT fields of the first sample
                let sample_field = |key: &str| -> Option<&str> {
                    if c.len() < 10 {
                        return None;
                    }
                    let i = c[8].split(':').position(|k| k == key)?;
                    c[9].split(':').nth(i)
                };
                let ad: Vec<f64> = sample_field("AD").map(|s| s.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
                let depth = info_list("DP").first().copied().flatten().or_else(|| sample_field("DP").and_then(|x| x.parse().ok()));
                for (ai, alt) in c[4].split(',').enumerate() {
                    if alt.is_empty() || c[3].is_empty() || alt == "." || alt == "*" || alt.starts_with('<') || !alt.is_ascii() || !c[3].is_ascii() {
                        continue;
                    }
                    // frequency of THIS allele: INFO AF[ai], else AD[ai + 1] / sum(AD)
                    let tot: f64 = ad.iter().sum();
                    let freq = af.get(ai).copied().flatten().or_else(|| (ad.len() > ai + 1 && tot > 0.0).then(|| ad[ai + 1] / tot));
                    items.push(Variant {
                        record: ri,
                        pos: pos1.saturating_sub(1),
                        id: c[2].to_string(),
                        reference: c[3].to_ascii_uppercase(),
                        alt: alt.to_ascii_uppercase(),
                        qual: c.get(5).and_then(|q| q.parse().ok()),
                        filter: c.get(6).unwrap_or(&".").to_string(),
                        depth,
                        freq,
                        kind: "snv",
                        effect: String::new(),
                        gene: None,
                        gene_id: None,
                        change: String::new(),
                        codon: String::new(),
                    });
                }
            }
            annotate(&mut items, g, model);
            TrackData::Variants { items }
        }
        "bedgraph" | "wig" => {
            let mut items: Vec<Vec<(u64, u64, f64)>> = vec![Vec::new(); nrec];
            let (mut cur, mut step, mut span, mut next) = (None::<usize>, 1u64, 1u64, 0u64);
            let mut variable = false;
            for line in text.lines() {
                let l = line.trim();
                if l.is_empty() || l.starts_with('#') || l.starts_with("track") || l.starts_with("browser") {
                    continue;
                }
                if l.starts_with("fixedStep") || l.starts_with("variableStep") {
                    variable = l.starts_with("variableStep");
                    span = 1;
                    step = 1;
                    for kv in l.split_whitespace().skip(1) {
                        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
                        match k {
                            "chrom" => {
                                cur = names.get(v, g);
                                if cur.is_none() {
                                    miss(v, &mut unmatched);
                                }
                            }
                            "start" => next = v.parse::<u64>().unwrap_or(1).saturating_sub(1),
                            "step" => step = v.parse().unwrap_or(1),
                            "span" => span = v.parse().unwrap_or(1),
                            _ => {}
                        }
                    }
                    continue;
                }
                let c: Vec<&str> = l.split_whitespace().collect();
                if fmt == "bedgraph" {
                    if c.len() < 4 {
                        continue;
                    }
                    let Some(ri) = names.get(c[0], g) else {
                        miss(c[0], &mut unmatched);
                        continue;
                    };
                    if let (Ok(s), Ok(e), Ok(v)) = (c[1].parse::<u64>(), c[2].parse::<u64>(), c[3].parse::<f64>()) {
                        items[ri].push((s, e, v));
                    }
                } else if let Some(ri) = cur {
                    if variable {
                        if let (Some(Ok(p)), Some(Ok(v))) = (c.first().map(|x| x.parse::<u64>()), c.get(1).map(|x| x.parse::<f64>())) {
                            items[ri].push((p.saturating_sub(1), p.saturating_sub(1) + span, v));
                        }
                    } else if let Some(Ok(v)) = c.first().map(|x| x.parse::<f64>()) {
                        items[ri].push((next, next + span, v));
                        next += step;
                    }
                }
            }
            let (mut mn, mut mx) = (f64::INFINITY, f64::NEG_INFINITY);
            for r in &mut items {
                r.sort_by_key(|x| x.0);
                for x in r.iter() {
                    mn = mn.min(x.2);
                    mx = mx.max(x.2);
                }
            }
            if !mn.is_finite() {
                mn = 0.0;
                mx = 0.0;
            }
            TrackData::Signal { items, min: mn, max: mx }
        }
        _ => {
            let mut items: Vec<Vec<Interval>> = vec![Vec::new(); nrec];
            for (ln, line) in text.lines().enumerate() {
                let l = line.trim_end();
                if l.is_empty() || l.starts_with('#') || l.starts_with("track") || l.starts_with("browser") {
                    continue;
                }
                let c: Vec<&str> = if l.contains('\t') { l.split('\t').collect() } else { l.split_whitespace().collect() };
                if c.len() < 3 {
                    if warnings.len() < 20 {
                        warnings.push(format!("line {}: fewer than 3 columns", ln + 1));
                    }
                    continue;
                }
                let Some(ri) = names.get(c[0], g) else {
                    miss(c[0], &mut unmatched);
                    continue;
                };
                let (Ok(s), Ok(e)) = (c[1].parse::<u64>(), c[2].parse::<u64>()) else {
                    if warnings.len() < 20 {
                        warnings.push(format!("line {}: start or end is not a number", ln + 1));
                    }
                    continue;
                };
                items[ri].push(Interval {
                    start: s,
                    end: e.max(s + 1),
                    strand: match c.get(5) {
                        Some(&"+") => 1,
                        Some(&"-") => -1,
                        _ => 0,
                    },
                    name: c.get(3).unwrap_or(&"").to_string(),
                    score: c.get(4).and_then(|x| x.parse().ok()),
                });
            }
            for r in &mut items {
                r.sort_by_key(|x| x.start);
            }
            TrackData::Intervals { items }
        }
    };
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    Ok(UserTrack { id, name, path: path.to_string(), format: fmt.to_string(), data, unmatched, warnings })
}

const AA3: &[(u8, &str)] = &[
    (b'A', "Ala"), (b'R', "Arg"), (b'N', "Asn"), (b'D', "Asp"), (b'C', "Cys"), (b'Q', "Gln"), (b'E', "Glu"), (b'G', "Gly"),
    (b'H', "His"), (b'I', "Ile"), (b'L', "Leu"), (b'K', "Lys"), (b'M', "Met"), (b'F', "Phe"), (b'P', "Pro"), (b'S', "Ser"),
    (b'T', "Thr"), (b'W', "Trp"), (b'Y', "Tyr"), (b'V', "Val"), (b'*', "Ter"),
];

fn aa3(a: u8) -> &'static str {
    AA3.iter().find(|x| x.0 == a).map(|x| x.1).unwrap_or("Xaa")
}

fn comp(b: u8) -> u8 {
    match b {
        b'A' => b'T',
        b'T' => b'A',
        b'C' => b'G',
        b'G' => b'C',
        x => x,
    }
}

/// Effect of each variant on the annotated genes.
pub fn annotate(vars: &mut [Variant], g: &Genome, model: &CountModel) {
    // genes per record: (start, end, strand, feature id)
    let mut genes: Vec<Vec<(u64, u64, i8, u32)>> = vec![Vec::new(); g.records.len()];
    for &fid in &model.features {
        let f = &g.features[fid as usize];
        if f.location.wraps_origin() {
            continue;
        }
        genes[f.record as usize].push((f.location.min_start(), f.location.max_end(), f.location.strand().as_i8(), fid));
    }
    for v in vars.iter_mut() {
        let rl = v.reference.len();
        let al = v.alt.len();
        v.kind = if rl == 1 && al == 1 {
            "snv"
        } else if rl == al {
            "mnv"
        } else if rl < al && v.alt.starts_with(&v.reference[..1]) {
            "insertion"
        } else if rl > al && v.reference.starts_with(&v.alt[..1]) {
            "deletion"
        } else {
            "complex"
        };
        let seq = &g.records[v.record].sequence;
        // the REF allele must match the genome, otherwise the VCF was made on another assembly
        if !seq.is_empty() {
            let a = v.pos as usize;
            let ok = seq.get(a..a + rl).is_some_and(|s| s.eq_ignore_ascii_case(v.reference.as_bytes()));
            if !ok {
                v.effect = "REF mismatch".into();
                v.change = format!("REF {} differs from the genome ({})", v.reference, seq.get(a..(a + rl).min(seq.len())).map(|s| String::from_utf8_lossy(s).to_string()).unwrap_or_else(|| "beyond the end".into()));
                continue;
            }
        }
        // In a VCF an insertion or deletion starts with one unchanged base: the change is at the next one.
        let at = if matches!(v.kind, "insertion" | "deletion") { v.pos + 1 } else { v.pos };
        let inside: Vec<&(u64, u64, i8, u32)> = genes[v.record].iter().filter(|x| x.0 <= at && at < x.1).collect();
        // prefer a CDS
        let cds = inside.iter().find(|x| g.features[x.3 as usize].kind == "CDS");
        if let Some(&&(_, _, _, fid)) = cds.or(inside.first()) {
            let f = &g.features[fid as usize];
            v.gene = Some(feature_label(f));
            v.gene_id = Some(fid);
            if f.kind != "CDS" || seq.is_empty() {
                v.effect = "non-coding gene".into();
                continue;
            }
            let table: u8 = f.qualifier("transl_table").and_then(|t| t.parse().ok()).unwrap_or(11);
            // /codon_start: a gene whose beginning is missing may start in the middle of a codon
            let skip = f.qualifier("codon_start").and_then(|x| x.parse::<usize>().ok()).map_or(0, |x| x.clamp(1, 3) - 1);
            let whole = extract(seq, &f.location);
            let cds_seq = whole.get(skip..).unwrap_or_default().to_vec();
            let has_start = skip == 0 && !f.location.partial5;
            // index of the variant's first base in the CDS (transcript order)
            let mut acc = 0u64;
            let mut idx = None;
            for s in &f.location.spans {
                if s.start <= at && at < s.end {
                    idx = Some(if s.strand == Strand::Reverse { acc + (s.end - 1 - at) } else { acc + (at - s.start) });
                }
                acc += s.end - s.start;
            }
            // (in an intron-like gap of a joined location, or in the incomplete first codon)
            let Some(idx) = idx.and_then(|i| i.checked_sub(skip as u64)) else {
                v.effect = "non-coding part of the gene".into();
                continue;
            };
            let rev = f.location.strand() == Strand::Reverse;
            match v.kind {
                "snv" | "mnv" => {
                    let mut mutated = cds_seq.clone();
                    for (k, b) in v.alt.bytes().enumerate() {
                        // positions along the genome; on the reverse strand they go backwards in the CDS
                        let i = if rev { idx as i64 - k as i64 } else { idx as i64 + k as i64 };
                        if i >= 0 && (i as usize) < mutated.len() {
                            mutated[i as usize] = if rev { comp(b) } else { b };
                        }
                    }
                    let lo = if rev { idx + 1 - al.min(idx as usize + 1) as u64 } else { idx };
                    let codon_i = (lo / 3) as usize;
                    let last = ((if rev { idx } else { idx + al as u64 - 1 }) / 3) as usize;
                    let (mut before, mut after) = (Vec::new(), Vec::new());
                    for c in codon_i..=last {
                        if c * 3 + 3 > cds_seq.len() {
                            break;
                        }
                        before.push(translate_codon(&cds_seq[c * 3..c * 3 + 3], table));
                        after.push(translate_codon(&mutated[c * 3..c * 3 + 3], table));
                    }
                    if codon_i * 3 + 3 <= cds_seq.len() {
                        v.codon = format!(
                            "{}>{}",
                            String::from_utf8_lossy(&cds_seq[codon_i * 3..codon_i * 3 + 3]),
                            String::from_utf8_lossy(&mutated[codon_i * 3..codon_i * 3 + 3])
                        );
                    }
                    let first_aa = before.first().copied().unwrap_or(b'X');
                    let first_new = after.first().copied().unwrap_or(b'X');
                    let starts: &[&str] = crate::seq::GENETIC_CODES.iter().find(|c| c.0 == table).map(|c| c.3).unwrap_or(&["ATG", "GTG", "TTG"]);
                    let at_start = has_start && codon_i == 0 && cds_seq.len() >= 3;
                    let new_first = if at_start { String::from_utf8_lossy(&mutated[0..3]).to_string() } else { String::new() };
                    v.effect = if at_start && !starts.contains(&new_first.as_str()) {
                        "start lost"
                    } else if at_start && new_first.as_bytes() != &cds_seq[0..3] {
                        // still an initiation codon of this genetic code, but a different one
                        "start changed"
                    } else if before == after {
                        "synonymous"
                    } else if after.contains(&b'*') && !before.contains(&b'*') {
                        "nonsense"
                    } else if before.contains(&b'*') && !after.contains(&b'*') {
                        "stop lost"
                    } else {
                        "missense"
                    }
                    .into();
                    v.change = if v.effect == "start changed" {
                        format!("start {} (weaker start)", v.codon)
                    } else if before == after {
                        format!("p.{}{}=", aa3(first_aa), codon_i + 1)
                    } else if before.len() == 1 {
                        format!("p.{}{}{}", aa3(first_aa), codon_i + 1, aa3(first_new))
                    } else {
                        format!("p.{}{}_{}delins{}", aa3(first_aa), codon_i + 1, codon_i + before.len(), after.iter().map(|&a| aa3(a)).collect::<String>())
                    };
                }
                _ => {
                    let diff = al as i64 - rl as i64;
                    let codon_i = idx / 3 + 1;
                    v.effect = if diff % 3 != 0 {
                        "frameshift".into()
                    } else if diff > 0 {
                        "in-frame insertion".into()
                    } else {
                        "in-frame deletion".into()
                    };
                    v.change = format!("codon {} ({:+} bp)", codon_i, diff);
                }
            }
        } else {
            // upstream of the nearest gene start on either strand (within 300 bp)
            let mut best: Option<(u64, u32)> = None;
            for &(s, e, st, fid) in &genes[v.record] {
                let d = if st > 0 && v.pos < s { s - v.pos } else if st < 0 && v.pos >= e { v.pos - e + 1 } else { continue };
                if d <= 300 && best.is_none_or(|b| d < b.0) {
                    best = Some((d, fid));
                }
            }
            if let Some((d, fid)) = best {
                let f = &g.features[fid as usize];
                v.effect = "upstream".into();
                v.gene = Some(feature_label(f));
                v.gene_id = Some(fid);
                v.change = format!("{} bp before the start", d);
            } else {
                v.effect = "intergenic".into();
            }
        }
    }
}
