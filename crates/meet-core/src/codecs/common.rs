//! Byte-level primitives shared by the line-based codecs (DSV8, SDIF).
//! Hot-loop helpers: they operate on slices and never allocate.

use std::borrow::Cow;
use std::hash::{Hasher, BuildHasherDefault};

use chrono::{NaiveDate, NaiveTime};

use super::SourceEncoding;

/// FxHash-style hasher: fast, non-cryptographic, well suited to the small
/// integer/tuple keys the parsers use in their lookup maps.
pub type FxBuildHasher = BuildHasherDefault<FxHasher>;

#[derive(Debug, Default)]
pub struct FxHasher {
    hash: u64,
}

const FX_SEED: u64 = 0x517c_c1b7_2722_0a95;

impl FxHasher {
    #[inline]
    fn add_to_hash(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_SEED);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.hash
    }

    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            let (chunk, rest) = bytes.split_at(8);
            self.add_to_hash(u64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])));
            bytes = rest;
        }
        if bytes.len() >= 4 {
            let (chunk, rest) = bytes.split_at(4);
            self.add_to_hash(u64::from(u32::from_le_bytes(chunk.try_into().unwrap_or([0; 4]))));
            bytes = rest;
        }
        for &b in bytes {
            self.add_to_hash(u64::from(b));
        }
    }
}

/// Decode raw file bytes into text according to the source encoding.
///
/// `Auto` (the default) is zero-copy when the input is valid UTF-8: it
/// returns a borrowed slice. Legacy Windows-1252 files are decoded in one
/// pass. A UTF-8 BOM is stripped in every mode.
#[must_use]
pub fn decode_input(input: &[u8], encoding: SourceEncoding) -> Cow<'_, str> {
    let input = if input.starts_with(b"\xEF\xBB\xBF") {
        &input[3..]
    } else {
        input
    };
    match encoding {
        SourceEncoding::Windows1252 => {
            encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(input)
                .0
        }
        SourceEncoding::Utf8 => String::from_utf8_lossy(input),
        SourceEncoding::Auto => match std::str::from_utf8(input) {
            Ok(s) => Cow::Borrowed(s),
            Err(_) => encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(input)
                .0,
        },
    }
}

/// Iterator over the lines of `input`, yielding
/// `(byte offset of the line start, line bytes without the terminator)`.
pub struct Lines<'a> {
    input: &'a [u8],
    pos: usize,
}

impl<'a> Lines<'a> {
    #[must_use]
    pub fn new(input: &'a [u8]) -> Self {
        Self { input, pos: 0 }
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = (usize, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.input.len() {
            return None;
        }

        let start = self.pos;
        let rest = &self.input[start..];

        if let Some(rel_nl) = memchr::memchr(b'\n', rest) {
            let nl = start + rel_nl;
            self.pos = nl + 1;
            let end = if nl > start && self.input[nl - 1] == b'\r' {
                nl - 1
            } else {
                nl
            };
            Some((start, &self.input[start..end]))
        } else {
            self.pos = self.input.len();
            let end = if self.input.last() == Some(&b'\r') {
                self.input.len() - 1
            } else {
                self.input.len()
            };
            Some((start, &self.input[start..end]))
        }
    }
}

/// A record line. Splitting off the record type and iterating the fields
/// together scan the line once with a plain byte loop — lines are short
/// (tens of bytes), so this beats per-separator `memchr` calls here.
///
/// Only the first `:` separates the record type from the body; any later
/// `:` is data (times like `00:01:44,89` contain colons) and stays inside
/// the field.
pub struct Record<'a> {
    line: &'a [u8],
}

impl<'a> Record<'a> {
    #[must_use]
    pub fn new(line: &'a [u8]) -> Self {
        Self { line }
    }

    /// Split off the record-type keyword, returning it together with a field
    /// iterator over the body. Returns `None` for lines without a record
    /// colon (e.g. `DATEIENDE`) or with a `;` before the first `:`.
    #[must_use]
    pub fn split(self) -> Option<(&'a [u8], Fields<'a>)> {
        let line = self.line;
        for (i, &b) in line.iter().enumerate() {
            match b {
                b':' => {
                    return Some((
                        &line[..i],
                        Fields {
                            line,
                            pos: i + 1,
                            done: false,
                        },
                    ));
                }
                b';' => return None, // ';' before any ':' → not a record line
                _ => {}
            }
        }
        None
    }
}

/// Iterator over the `;`-separated fields of a record body. Yields
/// `(line-relative byte offset, field bytes)`.
pub struct Fields<'a> {
    line: &'a [u8],
    pos: usize,
    done: bool,
}

impl<'a> Iterator for Fields<'a> {
    type Item = (usize, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let line = self.line;
        let mut i = self.pos;
        while i < line.len() {
            if line[i] == b';' {
                let start = self.pos;
                self.pos = i + 1;
                return Some((start, &line[start..i]));
            }
            i += 1;
        }
        self.done = true;
        if self.pos > line.len() {
            return None;
        }
        let start = self.pos;
        self.pos = line.len() + 1;
        Some((start, &line[start..]))
    }
}

/// Parse a swim-time field into milliseconds. DSV8 uses a decimal comma and
/// optional leading groups: `ss,hh`, `m:ss,hh`, `hh:mm:ss,hh`. Blank fields
/// yield `None`.
#[must_use]
pub fn swim_time_to_millis(field: &[u8]) -> Option<u32> {
    let f = field.trim_ascii();
    if f.is_empty() {
        return None;
    }
    let comma = memchr::memrchr(b',', f)?;
    let (hms, frac) = f.split_at(comma);
    let frac = &frac[1..];
    if frac.len() != 2 || !frac.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let hundredths = u32::from(frac[0] - b'0') * 10 + u32::from(frac[1] - b'0');
    let mut millis = hundredths * 10;
    let mut scale: u32 = 1_000; // seconds
    let mut groups = 0;
    for part in hms.split(|&b| b == b':').rev() {
        groups += 1;
        let v = match part {
            [a] if a.is_ascii_digit() => u32::from(a - b'0'),
            [a, b] if a.is_ascii_digit() && b.is_ascii_digit() => {
                u32::from(a - b'0') * 10 + u32::from(b - b'0')
            }
            _ => return None,
        };
        if groups > 3 {
            return None;
        }
        millis = millis.checked_add(v.checked_mul(scale)?)?;
        scale = scale.checked_mul(60)?;
    }
    Some(millis)
}

/// Parse a date field `TT.MM.JJJJ` (leading zeros per spec, but 1-2 digit
/// day/month are tolerated).
#[must_use]
pub fn parse_date(field: &[u8]) -> Option<NaiveDate> {
    let f = field.trim_ascii();
    let mut parts = f.split(|&b| b == b'.');
    let day = parse_digits(parts.next()?, 1, 2)?;
    let month = parse_digits(parts.next()?, 1, 2)?;
    let year = parse_digits(parts.next()?, 1, 4)?;
    if parts.next().is_some() {
        return None;
    }
    NaiveDate::from_ymd_opt(i32::try_from(year).ok()?, month, day)
}

/// Parse a clock-time field `HH:MM` (24-hour).
#[must_use]
pub fn parse_clock(field: &[u8]) -> Option<NaiveTime> {
    let f = field.trim_ascii();
    let mut parts = f.split(|&b| b == b':');
    let hour = parse_u32(parts.next()?)?;
    let minute = parse_u32(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    NaiveTime::from_hms_opt(hour, minute, 0)
}

/// Parse a money field `Betrag` (integer part, comma, exactly two decimals)
/// into cents.
#[must_use]
pub fn parse_amount_cents(field: &[u8]) -> Option<u32> {
    let f = field.trim_ascii();
    let comma = memchr::memchr(b',', f)?;
    let (whole, frac) = f.split_at(comma);
    let frac = &frac[1..];
    if frac.len() != 2 || !frac.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let cents = u32::from(frac[0] - b'0') * 10 + u32::from(frac[1] - b'0');
    parse_u32(whole)?.checked_mul(100)?.checked_add(cents)
}

#[must_use]
pub fn parse_u16(field: &[u8]) -> Option<u16> {
    u16::try_from(parse_u32(field)?).ok()
}

#[must_use]
pub fn parse_u32(field: &[u8]) -> Option<u32> {
    parse_digits(field.trim_ascii(), 1, 10)
}

/// Parse an ASCII digit run of `min..=max` digits into a u32.
fn parse_digits(field: &[u8], min: usize, max: usize) -> Option<u32> {
    if field.len() < min || field.len() > max || !field.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let mut acc: u32 = 0;
    for &b in field {
        acc = acc.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(acc)
}
