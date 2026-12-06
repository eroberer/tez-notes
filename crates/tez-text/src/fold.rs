//! Turkish-aware case handling.
//!
//! `fold` is for search: it maps text to a lowercase, accent-free form so that
//! "İSTANBUL", "Istanbul" and "istanbul" all match. It is applied both to
//! indexed text and to queries.
//!
//! `to_lower_tr` / `to_upper_tr` are for display and follow Turkish rules
//! (I ↔ ı, İ ↔ i). `cmp_tr` sorts names in Turkish alphabetical order.

use std::cmp::Ordering;

/// Lowercase and strip accents for search matching.
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'I' | 'İ' | 'ı' | 'i' | 'Î' | 'î' | 'Ì' | 'ì' | 'Í' | 'í' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ç' | 'ç' => out.push('c'),
            'Ö' | 'ö' => out.push('o'),
            'Ü' | 'ü' | 'Û' | 'û' | 'Ù' | 'ù' | 'Ú' | 'ú' => out.push('u'),
            'Â' | 'â' | 'À' | 'à' | 'Á' | 'á' | 'Ä' | 'ä' => out.push('a'),
            'É' | 'é' | 'È' | 'è' | 'Ê' | 'ê' | 'Ë' | 'ë' => out.push('e'),
            // Combining diacritical marks (e.g. the dot left by lowercasing İ elsewhere).
            '\u{0300}'..='\u{036F}' => {}
            _ => out.extend(ch.to_lowercase()),
        }
    }
    out
}

/// Lowercase with Turkish rules: `I` → `ı`, `İ` → `i`.
pub fn to_lower_tr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'I' => out.push('ı'),
            'İ' => out.push('i'),
            _ => out.extend(ch.to_lowercase()),
        }
    }
    out
}

/// Uppercase with Turkish rules: `i` → `İ`, `ı` → `I`.
pub fn to_upper_tr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'i' => out.push('İ'),
            'ı' => out.push('I'),
            _ => out.extend(ch.to_uppercase()),
        }
    }
    out
}

const ALPHABET_TR: &str = "abcçdefgğhıijklmnoöpqrsştuüvwxyz";

fn rank(ch: char) -> u32 {
    if ch.is_ascii_digit() {
        return ch as u32;
    }
    match ALPHABET_TR.chars().position(|c| c == ch) {
        Some(i) => 100 + i as u32,
        None => 1000 + ch as u32,
    }
}

/// Compare two names in Turkish alphabetical order, ignoring case.
pub fn cmp_tr(a: &str, b: &str) -> Ordering {
    let a = to_lower_tr(a);
    let b = to_lower_tr(b);
    let mut ai = a.chars().map(rank);
    let mut bi = b.chars().map(rank);
    loop {
        match (ai.next(), bi.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) if x != y => return x.cmp(&y),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_matches_turkish_variants() {
        assert_eq!(fold("İSTANBUL"), "istanbul");
        assert_eq!(fold("Istanbul"), "istanbul");
        assert_eq!(fold("ıstanbul"), "istanbul");
        assert_eq!(fold("Şeker Ğ Çiçek Öykü Üzüm"), "seker g cicek oyku uzum");
        assert_eq!(fold("Toplantı NOTLARI"), "toplanti notlari");
    }

    #[test]
    fn fold_drops_combining_marks() {
        assert_eq!(fold("i\u{0307}stanbul"), "istanbul");
    }

    #[test]
    fn case_rules_follow_turkish() {
        assert_eq!(to_lower_tr("IŞIK İzmir"), "ışık izmir");
        assert_eq!(to_upper_tr("ışık izmir"), "IŞIK İZMİR");
    }

    #[test]
    fn sorts_in_turkish_order() {
        let mut names = vec!["Zeytin", "çay", "Cam", "ılık", "İnce", "Şemsiye", "Sabah", "Öykü", "Ocak", "10 not"];
        names.sort_by(|a, b| cmp_tr(a, b));
        assert_eq!(names, vec!["10 not", "Cam", "çay", "ılık", "İnce", "Ocak", "Öykü", "Sabah", "Şemsiye", "Zeytin"]);
    }
}
