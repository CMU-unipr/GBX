//! Interval index over the features of one record.
//!
//! Items are sorted by start with a running maximum of their ends, so a query
//! scans backwards from the last item starting before the query end and stops
//! as soon as no earlier item can reach the query start. Very long features
//! (e.g. `source`) are kept apart so they do not defeat the pruning.

const LONG: u64 = 200_000;

#[derive(Debug, Default, Clone)]
pub struct IntervalIndex {
    starts: Vec<u64>,
    ends: Vec<u64>,
    ids: Vec<u32>,
    max_end: Vec<u64>,
    long: Vec<(u64, u64, u32)>,
}

impl IntervalIndex {
    pub fn build(mut items: Vec<(u64, u64, u32)>) -> Self {
        let (long, mut short): (Vec<_>, Vec<_>) =
            items.drain(..).partition(|(s, e, _)| e.saturating_sub(*s) > LONG);
        short.sort_unstable_by_key(|&(s, e, id)| (s, e, id));
        let mut idx = IntervalIndex {
            starts: Vec::with_capacity(short.len()),
            ends: Vec::with_capacity(short.len()),
            ids: Vec::with_capacity(short.len()),
            max_end: Vec::with_capacity(short.len()),
            long,
        };
        let mut m = 0;
        for (s, e, id) in short {
            m = m.max(e);
            idx.starts.push(s);
            idx.ends.push(e);
            idx.ids.push(id);
            idx.max_end.push(m);
        }
        idx
    }

    pub fn len(&self) -> usize {
        self.ids.len() + self.long.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Ids of items overlapping `[start, end)`; zero-length items at `start`
    /// are included. Unique ids, unordered.
    pub fn query(&self, start: u64, end: u64) -> Vec<u32> {
        let mut out = Vec::new();
        let hi = self.starts.partition_point(|&s| s < end.max(start + 1));
        let mut i = hi;
        while i > 0 {
            i -= 1;
            if self.max_end[i] < start || (self.max_end[i] == start && self.starts[i] < start) {
                break;
            }
            let (s, e) = (self.starts[i], self.ends[i]);
            if e > start || (s == e && s >= start) {
                out.push(self.ids[i]);
            }
        }
        for &(s, e, id) in &self.long {
            if s < end && e > start {
                out.push(id);
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_brute_force() {
        // deterministic pseudo-random intervals
        let mut x: u64 = 12345;
        let mut next = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x
        };
        let mut items = Vec::new();
        for id in 0..3000u32 {
            let s = next() % 1_000_000;
            let len = if id % 500 == 0 { 400_000 } else { next() % 5000 };
            items.push((s, s + len, id));
        }
        let idx = IntervalIndex::build(items.clone());
        for _ in 0..300 {
            let a = next() % 1_000_000;
            let b = a + next() % 20_000 + 1;
            let mut want: Vec<u32> = items
                .iter()
                .filter(|(s, e, _)| *s < b && *e > a)
                .map(|t| t.2)
                .collect();
            want.sort_unstable();
            assert_eq!(idx.query(a, b), want);
        }
    }
}
