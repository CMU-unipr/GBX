//! FASTA parser (multi-record).

use crate::model::Record;

pub fn parse_fasta(text: &str) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    for line in text.lines() {
        if let Some(h) = line.strip_prefix('>') {
            let h = h.trim();
            let (name, def) = match h.find(char::is_whitespace) {
                Some(i) => (&h[..i], h[i..].trim()),
                None => (h, ""),
            };
            out.push(Record {
                name: name.to_string(),
                accession: name.to_string(),
                definition: def.to_string(),
                ..Default::default()
            });
        } else if let Some(r) = out.last_mut() {
            r.sequence.extend(
                line.bytes()
                    .filter(|b| b.is_ascii_alphabetic() || *b == b'*' || *b == b'-')
                    .map(|b| b.to_ascii_uppercase()),
            );
        }
    }
    for r in &mut out {
        r.length = r.sequence.len() as u64;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn two_records() {
        let r = super::parse_fasta(">chr1 first one\nACGT\nacgt\n>chr2\nNNNN\n");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "chr1");
        assert_eq!(r[0].definition, "first one");
        assert_eq!(r[0].sequence, b"ACGTACGT");
        assert_eq!(r[1].length, 4);
    }
}
