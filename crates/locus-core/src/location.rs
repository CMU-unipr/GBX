//! Parser for INSDC feature locations (GenBank / EMBL / DDBJ), e.g.
//! `complement(join(<1..120,200..>350))`.

use crate::model::{Location, Span, Strand};

#[derive(Default)]
struct Flags {
    low_partial: bool,
    high_partial: bool,
    remote: bool,
}

struct Parser<'a> {
    s: &'a [u8],
    pos: usize,
    flags: Flags,
}

/// Parse a location string. Whitespace is ignored. Positions are converted to
/// 0-based half-open spans in biological order.
pub fn parse_location(text: &str) -> Result<Location, String> {
    let cleaned: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if cleaned.is_empty() {
        return Err("location vuota".into());
    }
    let mut p = Parser {
        s: &cleaned,
        pos: 0,
        flags: Flags::default(),
    };
    let spans = p.expr()?;
    if p.pos != p.s.len() {
        return Err(format!(
            "testo inatteso in posizione {} nella location '{}'",
            p.pos + 1,
            text.trim()
        ));
    }
    let mut loc = Location {
        spans,
        partial5: false,
        partial3: false,
        has_remote: p.flags.remote,
    };
    let reverse = loc.strand() == Strand::Reverse;
    if reverse {
        loc.partial5 = p.flags.high_partial;
        loc.partial3 = p.flags.low_partial;
    } else {
        loc.partial5 = p.flags.low_partial;
        loc.partial3 = p.flags.high_partial;
    }
    Ok(loc)
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.pos).copied()
    }

    fn eat(&mut self, c: u8) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.eat(c) {
            Ok(())
        } else {
            Err(format!(
                "atteso '{}' in posizione {}",
                c as char,
                self.pos + 1
            ))
        }
    }

    fn word(&mut self) -> &'a [u8] {
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_alphabetic() || c == b'_' || c == b'-' {
                self.pos += 1;
            } else {
                break;
            }
        }
        &self.s[start..self.pos]
    }

    fn expr(&mut self) -> Result<Vec<Span>, String> {
        let save = self.pos;
        let w = self.word();
        if !w.is_empty() && self.peek() == Some(b'(') {
            let name = std::str::from_utf8(w).unwrap_or("").to_ascii_lowercase();
            self.pos += 1; // '('
            let out = match name.as_str() {
                "complement" => {
                    let inner = self.expr()?;
                    inner
                        .into_iter()
                        .rev()
                        .map(|s| Span {
                            start: s.start,
                            end: s.end,
                            strand: s.strand.flip(),
                        })
                        .collect()
                }
                "join" | "order" | "bond" | "one-of" => {
                    let mut all = Vec::new();
                    loop {
                        all.extend(self.expr()?);
                        if !self.eat(b',') {
                            break;
                        }
                    }
                    all
                }
                "gap" => {
                    // gap(), gap(100), gap(unk100): no spans
                    while let Some(c) = self.peek() {
                        if c == b')' {
                            break;
                        }
                        self.pos += 1;
                    }
                    Vec::new()
                }
                other => return Err(format!("operatore di location sconosciuto '{}'", other)),
            };
            self.expect(b')')?;
            return Ok(out);
        }
        // Not an operator: either a remote reference (ACC.1:1..10) or a range.
        self.pos = save;
        self.range()
    }

    fn range(&mut self) -> Result<Vec<Span>, String> {
        // Remote reference: everything up to ':' that is not a pure position.
        if let Some(colon) = self.s[self.pos..].iter().position(|&c| c == b':') {
            let stop = self.s[self.pos..]
                .iter()
                .position(|&c| c == b',' || c == b')')
                .unwrap_or(self.s.len() - self.pos);
            if colon < stop {
                self.pos += stop;
                self.flags.remote = true;
                return Ok(Vec::new());
            }
        }
        let (a, a_low) = self.point()?;
        if self.eat(b'.') {
            if self.eat(b'.') {
                let (b, b_high) = self.point()?;
                if a_low {
                    self.flags.low_partial = true;
                }
                if b_high {
                    self.flags.high_partial = true;
                }
                let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                return Ok(vec![Span {
                    start: lo.saturating_sub(1),
                    end: hi,
                    strand: Strand::Forward,
                }]);
            }
            // a.b : a single base somewhere between a and b
            let (b, _) = self.point()?;
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            return Ok(vec![Span {
                start: lo.saturating_sub(1),
                end: hi,
                strand: Strand::Forward,
            }]);
        }
        if self.eat(b'^') {
            // site between two bases: zero-length span after base a
            let _ = self.point()?;
            return Ok(vec![Span {
                start: a,
                end: a,
                strand: Strand::Forward,
            }]);
        }
        // Single base
        if a_low {
            self.flags.low_partial = true;
        }
        Ok(vec![Span {
            start: a.saturating_sub(1),
            end: a,
            strand: Strand::Forward,
        }])
    }

    /// Returns (position, partial flag). `<` marks a low partial,
    /// `>` a high partial; the caller decides which one applies.
    fn point(&mut self) -> Result<(u64, bool), String> {
        let mut partial = false;
        if self.eat(b'<') {
            partial = true;
            self.flags.low_partial = true;
        } else if self.eat(b'>') {
            partial = true;
            self.flags.high_partial = true;
        }
        let start = self.pos;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if start == self.pos {
            return Err(format!("atteso un numero in posizione {}", self.pos + 1));
        }
        let n: u64 = std::str::from_utf8(&self.s[start..self.pos])
            .unwrap()
            .parse()
            .map_err(|_| "numero troppo grande".to_string())?;
        // a trailing '>' after a number (e.g. "100>") is tolerated as partial
        if self.eat(b'>') {
            self.flags.high_partial = true;
            partial = true;
        }
        Ok((n, partial))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(t: &str) -> Vec<(u64, u64, i8)> {
        parse_location(t)
            .unwrap()
            .spans
            .iter()
            .map(|s| (s.start, s.end, s.strand.as_i8()))
            .collect()
    }

    #[test]
    fn simple_range() {
        assert_eq!(spans("1..100"), vec![(0, 100, 1)]);
        assert_eq!(spans("467"), vec![(466, 467, 1)]);
    }

    #[test]
    fn complement_join() {
        assert_eq!(
            spans("complement(join(10..20,30..40))"),
            vec![(29, 40, -1), (9, 20, -1)]
        );
        assert_eq!(
            spans("join(complement(30..40),complement(10..20))"),
            vec![(29, 40, -1), (9, 20, -1)]
        );
    }

    #[test]
    fn partials() {
        let l = parse_location("<1..>300").unwrap();
        assert!(l.partial5 && l.partial3);
        let l = parse_location("complement(<1..300)").unwrap();
        assert!(!l.partial5 && l.partial3);
        let l = parse_location("complement(10..>300)").unwrap();
        assert!(l.partial5 && !l.partial3);
    }

    #[test]
    fn whitespace_and_multiline() {
        assert_eq!(
            spans("join(1..10,\n                     20..30)"),
            vec![(0, 10, 1), (19, 30, 1)]
        );
    }

    #[test]
    fn remote_and_gap() {
        let l = parse_location("join(J00194.1:100..202,1..50,gap(100),60..70)").unwrap();
        assert!(l.has_remote);
        assert_eq!(l.spans.len(), 2);
    }

    #[test]
    fn between_and_site() {
        assert_eq!(spans("123^124"), vec![(123, 123, 1)]);
        assert_eq!(spans("102.110"), vec![(101, 110, 1)]);
    }

    #[test]
    fn wraps_origin() {
        let l = parse_location("join(4000..4200,1..100)").unwrap();
        assert!(l.wraps_origin());
        let l = parse_location("complement(join(4000..4200,1..100))").unwrap();
        assert!(l.wraps_origin());
        let l = parse_location("join(1..100,200..300)").unwrap();
        assert!(!l.wraps_origin());
    }

    #[test]
    fn errors() {
        assert!(parse_location("").is_err());
        assert!(parse_location("foo(1..2)").is_err());
        assert!(parse_location("join(1..2").is_err());
    }
}
