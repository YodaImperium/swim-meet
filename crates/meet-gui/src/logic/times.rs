//! Parsing of hand-entered swim times: `m:ss,cc`, `m:ss.cc`, `ss,cc`,
//! `ss.cc`, `h:mm:ss,cc` (comma or dot decimal separator) into millis.

/// Parse a swim time string into milliseconds. Returns `None` on garbage.
pub fn parse_time(s: &str) -> Option<u32> {
    let s = s.trim().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(':').collect();
    let mut total_secs: u64 = 0;
    let mut frac_ms: u64 = 0;
    for (i, part) in parts.iter().enumerate() {
        let (int, frac) = part.split_once('.').unwrap_or((*part, ""));
        let secs: u64 = int.parse().ok()?;
        total_secs = total_secs.checked_mul(60)?.checked_add(secs)?;
        if i == parts.len() - 1 && !frac.is_empty() {
            let mut f = frac.to_string();
            while f.len() < 3 {
                f.push('0');
            }
            frac_ms = f[..3].parse::<u64>().ok()?;
        }
    }
    u32::try_from(total_secs.checked_mul(1000)?.checked_add(frac_ms)?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_common_forms() {
        assert_eq!(parse_time("1:23,45"), Some(83_450));
        assert_eq!(parse_time("1:23.45"), Some(83_450));
        assert_eq!(parse_time("83.45"), Some(83_450));
        assert_eq!(parse_time("59,99"), Some(59_990));
        assert_eq!(parse_time("0:05,5"), Some(5_500)); // one decimal digit
        assert_eq!(parse_time("2:00:00,00"), Some(7_200_000));
        assert_eq!(parse_time("  45  "), Some(45_000));
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse_time(""), None);
        assert_eq!(parse_time("abc"), None);
        assert_eq!(parse_time("1:2x,00"), None);
        assert_eq!(parse_time(":"), None);
    }
}
