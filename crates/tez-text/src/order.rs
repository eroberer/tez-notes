//! Ordering keys for drag-and-drop lists (cards, pages, notebooks).
//!
//! Each item stores a short string key. To put an item between two others we
//! make a new key that sorts between their keys, so moving one card updates
//! one row instead of renumbering the whole column. Keys use base-62 digits
//! and plain byte-wise comparison (SQLite `ORDER BY position` works as is).

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE: usize = 62;

fn idx(b: u8) -> usize {
    DIGITS.iter().position(|&d| d == b).expect("invalid ordering key digit")
}

/// A key that sorts strictly after `before` and strictly before `after`.
/// `None` means "start of list" / "end of list".
///
/// Panics if `before >= after`.
pub fn key_between(before: Option<&str>, after: Option<&str>) -> String {
    let a = before.unwrap_or("");
    match (before, after) {
        (Some(a), Some(b)) => {
            assert!(a < b, "key_between: {a:?} must sort before {b:?}");
            midpoint(a, Some(b))
        }
        // Appending: bump the first digit that is not the largest one, so
        // keys stay short when many items are added to the end of a list.
        (Some(a), None) if !a.is_empty() => {
            match a.bytes().position(|c| c != DIGITS[BASE - 1]) {
                Some(i) => format!("{}{}", &a[..i], DIGITS[idx(a.as_bytes()[i]) + 1] as char),
                None => format!("{a}1"),
            }
        }
        // Prepending: step the first digit down when there is room.
        (None, Some(b)) => match b.as_bytes().first().map(|&c| idx(c)) {
            Some(d) if d > 1 => (DIGITS[d - 1] as char).to_string(),
            _ => midpoint("", Some(b)),
        },
        _ => midpoint(a, None),
    }
}

fn midpoint(a: &str, b: Option<&str>) -> String {
    let ab = a.as_bytes();
    if let Some(b) = b {
        let bb = b.as_bytes();
        // Shared prefix (treating a missing digit in `a` as '0').
        let mut n = 0;
        while n < bb.len() && ab.get(n).copied().unwrap_or(b'0') == bb[n] {
            n += 1;
        }
        if n > 0 {
            let rest_a = if n < ab.len() { &a[n..] } else { "" };
            return format!("{}{}", &b[..n], midpoint(rest_a, Some(&b[n..])));
        }
    }
    let da = ab.first().map(|&c| idx(c)).unwrap_or(0);
    let db = b.and_then(|b| b.as_bytes().first().map(|&c| idx(c))).unwrap_or(BASE);
    if db - da > 1 {
        let mid = (da + db) / 2;
        return (DIGITS[mid] as char).to_string();
    }
    match b {
        Some(b) if b.len() > 1 => b[..1].to_string(),
        _ => {
            let rest_a = if ab.len() > 1 { &a[1..] } else { "" };
            format!("{}{}", DIGITS[da] as char, midpoint(rest_a, None))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_key_and_neighbours() {
        let k = key_between(None, None);
        assert!(!k.is_empty());
        let before = key_between(None, Some(&k));
        let after = key_between(Some(&k), None);
        assert!(before < k && k < after);
    }

    #[test]
    fn appending_stays_short() {
        let mut last: Option<String> = None;
        for _ in 0..1000 {
            let k = key_between(last.as_deref(), None);
            if let Some(l) = &last {
                assert!(*l < k);
            }
            last = Some(k);
        }
        assert!(last.unwrap().len() <= 20);
    }

    #[test]
    fn repeated_inserts_between_two_keys() {
        let lo = key_between(None, None);
        let mut hi = key_between(Some(&lo), None);
        for _ in 0..200 {
            let mid = key_between(Some(&lo), Some(&hi));
            assert!(lo < mid && mid < hi, "{lo} < {mid} < {hi}");
            assert!(!mid.ends_with('0'));
            hi = mid;
        }
    }

    #[test]
    fn inserting_at_the_front_repeatedly() {
        let mut first = key_between(None, None);
        for _ in 0..200 {
            let k = key_between(None, Some(&first));
            assert!(k < first);
            assert!(!k.is_empty());
            first = k;
        }
    }

    #[test]
    #[should_panic]
    fn rejects_wrong_order() {
        key_between(Some("b"), Some("a"));
    }
}
