//! Byte-level primitives shared by the line-based codecs (DSV8, SDIF).
//! Hot-loop helpers: they operate on slices and never allocate.

// Frame only — fields and parameters become used once the bodies are implemented.
#![allow(dead_code, unused_variables)]

use std::borrow::Cow;

use super::SourceEncoding;

/// Decode raw file bytes into text according to the source encoding.
#[must_use]
pub fn decode_input(input: &[u8], encoding: SourceEncoding) -> Cow<'_, str> {
    match encoding {
        SourceEncoding::Windows1252 => {
            encoding_rs::WINDOWS_1252
                .decode_without_bom_handling(input)
                .0
        }
        SourceEncoding::Utf8 => String::from_utf8_lossy(input),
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

        match memchr::memchr(b'\n', rest) {
            Some(rel_nl) => {
                let nl = start + rel_nl;
                self.pos = nl + 1;
                let end = if nl > start && self.input[nl - 1] == b'\r' {
                    nl - 1
                } else {
                    nl
                };
                Some((start, &self.input[start..end]))
            }
            None => {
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
}

/// Split a DSV8 line at the first `:` into
/// `(record-type keyword, byte offset of the ':', rest of line after ':')`.
/// Returns `None` for lines without a `:` (e.g. `DATEIENDE`).
#[must_use]
pub fn split_record_type(line: &[u8]) -> Option<(&[u8], usize, &[u8])> {
    // TODO: memchr(b':', line) — keyword = &line[..colon], rest = &line[colon+1..]
    todo!()
}

/// Iterator over the `;`-separated fields of a record body (the part after
/// the record-type colon)
pub struct Fields<'a> {
    line: &'a [u8],
    pos: usize,
}

impl<'a> Fields<'a> {
    #[must_use]
    pub fn new(line: &'a [u8]) -> Self {
        Self { line, pos: 0 }
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = (usize, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        if self.pos >= self.line.len() {
            return None;
        }

        let start = self.pos;
        let rest = &self.line[start..];

        match memchr::memchr(b';', rest) {
            Some(rel_nl) => {
                let nl = start + rel_nl;
                self.pos = nl + 1;
                let end = if nl > start && self.line[nl - 1] == b'\r' {
                    nl - 1
                } else {
                    nl
                };
                Some((start, &self.line[start..end]))
            }
            None => {
                self.pos = self.line.len();
                let end = if self.line.last() == Some(&b'\r') {
                    self.line.len() - 1
                } else {
                    self.line.len()
                };
                Some((start, &self.line[start..end]))
            }
        }
    }
}

/// Parse a swim-time field into milliseconds. DSV8 uses a decimal comma and
/// optional hours: `ss,hh`, `m:ss,hh`, `hh:mm:ss,hh`; blank or the sentinel
/// for "no time" yields `None`.
#[must_use]
pub fn swim_time_to_millis(field: &[u8]) -> Option<u32> {
    todo!()
}

/// Parse a fixed-width unsigned integer field (blank-padded allowed).
#[must_use]
pub fn parse_u16(field: &[u8]) -> Option<u16> {
    u16::try_from(parse_u32(field)?).ok()
}

/// Parse a fixed-width unsigned integer field (blank-padded allowed).
#[must_use]
pub fn parse_u32(field: &[u8]) -> Option<u32> {
    let field = field.trim_ascii();
    if field.is_empty() {
        return None;
    }
    let mut acc: u32 = 0;
    for &b in field {
        if !b.is_ascii_digit() {
            return None;
        }
        acc = acc.checked_mul(10)?.checked_add(u32::from(b - b'0'))?;
    }
    Some(acc)
}
