//! Find in page. Matching ignores case and Turkish accents the same way
//! search does (`fold`), so "istanbul" finds "İSTANBUL", but the ranges
//! returned are byte ranges in the original text.

use std::ops::Range;

use crate::blocks::Block;
use crate::fold::fold;

/// Non-overlapping matches of `query` in `text`.
pub fn find_in(text: &str, query: &str) -> Vec<Range<usize>> {
    let q: Vec<char> = fold(query).chars().collect();
    if q.is_empty() {
        return Vec::new();
    }
    // Each folded char with the byte range of the original char it came from.
    let mut items: Vec<(char, usize, usize)> = Vec::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        let end = i + c.len_utf8();
        let mut buf = [0u8; 4];
        for fc in fold(c.encode_utf8(&mut buf)).chars() {
            items.push((fc, i, end));
        }
    }
    let mut out = Vec::new();
    let mut start = 0;
    while start + q.len() <= items.len() {
        if items[start..start + q.len()].iter().zip(&q).all(|((a, _, _), b)| a == b) {
            let first = items[start].1;
            let last = items[start + q.len() - 1].2;
            out.push(first..last);
            start += q.len();
        } else {
            start += 1;
        }
    }
    out
}

/// Matches in every block, as `(block index, byte range)`.
pub fn find_all(blocks: &[Block], query: &str) -> Vec<(usize, Range<usize>)> {
    blocks.iter().enumerate().flat_map(|(ix, b)| find_in(&b.text, query).into_iter().map(move |r| (ix, r))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blocks::parse;

    #[test]
    fn folds_turkish_and_case() {
        let t = "İSTANBUL ve istanbul, Istanbul";
        let m = find_in(t, "istanbul");
        assert_eq!(m.len(), 3);
        assert_eq!(&t[m[0].clone()], "İSTANBUL");
        assert_eq!(&t[m[2].clone()], "Istanbul");
        assert_eq!(find_in("Çiğdem", "cigdem"), vec![0.."Çiğdem".len()]);
    }

    #[test]
    fn non_overlapping_and_empty() {
        assert_eq!(find_in("aaaa", "aa"), vec![0..2, 2..4]);
        assert!(find_in("abc", "").is_empty());
        assert!(find_in("abc", "x").is_empty());
    }

    #[test]
    fn across_blocks() {
        let b = parse("# Kanban\n\nkanban panosu\n");
        assert_eq!(find_all(&b, "KANBAN"), vec![(0, 0..6), (1, 0..6)]);
    }
}
