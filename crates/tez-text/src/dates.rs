//! Month names and parsing of typed dates and times (alarm fields).
//! Turkish (`tr = true`) and English.

const TR_SHORT: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
const TR_LONG: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const EN_SHORT: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const EN_LONG: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "Ara" / "Dec" for month 1–12.
pub fn month_short(month: u32, tr: bool) -> &'static str {
    let ix = (month.clamp(1, 12) - 1) as usize;
    if tr {
        TR_SHORT[ix]
    } else {
        EN_SHORT[ix]
    }
}

/// "Aralık" / "December" for month 1–12.
pub fn month_long(month: u32, tr: bool) -> &'static str {
    let ix = (month.clamp(1, 12) - 1) as usize;
    if tr {
        TR_LONG[ix]
    } else {
        EN_LONG[ix]
    }
}

fn days_in_month(y: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 0,
    }
}

fn month_from_name(s: &str) -> Option<u32> {
    let f = crate::fold(s);
    if f.chars().count() < 3 {
        return None;
    }
    let all = TR_LONG.iter().chain(EN_LONG.iter());
    all.enumerate().find(|(_, name)| crate::fold(name).starts_with(&f)).map(|(i, _)| (i % 12) as u32 + 1)
}

/// A typed date: `6.12.2026`, `6/12/2026`, `2026-12-06` or `6 Ara 2026`
/// (`6 December 2026`). The year may be left out (`6.12`, `6 Ara`) and is
/// then `default_year`. Returns (year, month, day).
pub fn parse_date(s: &str, default_year: i32) -> Option<(i32, u32, u32)> {
    let s = s.trim().trim_end_matches(',');
    let parts: Vec<&str> = s.split(|c: char| c == '.' || c == '/' || c == '-' || c.is_whitespace() || c == ',').filter(|p| !p.is_empty()).collect();
    let num = |p: &str| p.parse::<i64>().ok();
    let (y, m, d) = match parts.as_slice() {
        [a, b, c] if a.len() == 4 => (num(a)?, num(b)?, num(c)?),
        [d, m, y] => {
            let m = num(m).or_else(|| month_from_name(m).map(i64::from))?;
            let mut y = num(y)?;
            if y < 100 {
                y += 2000;
            }
            (y, m, num(d)?)
        }
        [d, m] => (default_year as i64, num(m).or_else(|| month_from_name(m).map(i64::from))?, num(d)?),
        _ => return None,
    };
    let (y, m, d) = (i32::try_from(y).ok()?, u32::try_from(m).ok()?, u32::try_from(d).ok()?);
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) || !(1970..=9999).contains(&y) {
        return None;
    }
    Some((y, m, d))
}

/// A typed time: `17:00`, `9.30`, `9` or `0930`. Returns (hour, minute).
pub fn parse_time(s: &str) -> Option<(u32, u32)> {
    let s = s.trim();
    let (h, m) = match s.split_once([':', '.']) {
        Some((h, m)) => (h.trim().parse::<u32>().ok()?, m.trim().parse::<u32>().ok()?),
        None if s.len() == 4 && s.chars().all(|c| c.is_ascii_digit()) => (s[..2].parse().ok()?, s[2..].parse().ok()?),
        None => (s.parse::<u32>().ok()?, 0),
    };
    (h < 24 && m < 60).then_some((h, m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(parse_date("6.12.2026", 2000), Some((2026, 12, 6)));
        assert_eq!(parse_date("06/12/26", 2000), Some((2026, 12, 6)));
        assert_eq!(parse_date("2026-12-06", 2000), Some((2026, 12, 6)));
        assert_eq!(parse_date("6 Ara 2026", 2000), Some((2026, 12, 6)));
        assert_eq!(parse_date("6 aralık", 2027), Some((2027, 12, 6)));
        assert_eq!(parse_date("29 Şub 2027", 2000), None);
        assert_eq!(parse_date("29 Feb 2028", 2000), Some((2028, 2, 29)));
        assert_eq!(parse_date("6 December 2026", 2000), Some((2026, 12, 6)));
        assert_eq!(parse_date("hello", 2000), None);
        assert_eq!(parse_date("32.1.2026", 2000), None);
    }

    #[test]
    fn times() {
        assert_eq!(parse_time("17:00"), Some((17, 0)));
        assert_eq!(parse_time("9.30"), Some((9, 30)));
        assert_eq!(parse_time("9"), Some((9, 0)));
        assert_eq!(parse_time("0930"), Some((9, 30)));
        assert_eq!(parse_time("24:00"), None);
        assert_eq!(parse_time("ab"), None);
    }

    #[test]
    fn month_names() {
        assert_eq!(month_short(12, true), "Ara");
        assert_eq!(month_long(2, true), "Şubat");
        assert_eq!(month_short(5, false), "May");
    }
}
