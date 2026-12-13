//! File-format codecs. Each supported format implements [`Codec`]; all of them
//! report problems through [`DiagnosticCollector`] and never panic on bad input.
//!
//! Codecs parse UTF-8 text and return reports that borrow from the input
//! (zero-copy). Raw file bytes in a legacy encoding are decoded by the caller
//! with [`common::decode_input`] before parsing.

pub mod common;
pub mod dsv8;
pub mod lenex;
pub mod sdif;

use crate::diagnostics::{Diagnostic, ParseError};
use crate::model::Meet;

/// How the raw file bytes are encoded before parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceEncoding {
    /// Detect per file (the default): valid UTF-8 (with optional BOM) is used
    /// as-is — DSV Standard 8 files are UTF-8 — anything else is decoded as
    /// legacy Windows-1252, as produced by older German meet software.
    #[default]
    Auto,
    /// Legacy DSV format 7 files as produced by older meet software.
    Windows1252,
    /// Strict UTF-8 (lossy).
    Utf8,
}

/// Knobs for a single parse run.
#[derive(Debug, Clone)]
pub struct ParseOptions {
    /// If true, abort with [`ParseError`] on the first error-severity
    /// diagnostic. If false (default), parse best-effort and return all
    /// diagnostics in the report.
    pub strict: bool,
    /// Cap on collected diagnostics, so garbage input cannot exhaust memory.
    pub max_diagnostics: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            strict: false,
            max_diagnostics: 1_000,
        }
    }
}

/// The output of a successful (possibly lenient) parse. The [`Meet`] borrows
/// its text from the input buffer (`Cow::Borrowed` slices — zero-copy);
/// diagnostics own their message strings (they are the cold path).
#[derive(Debug)]
pub struct ParseReport<'a> {
    pub meet: Meet<'a>,
    pub diagnostics: Vec<Diagnostic>,
}

/// A meet file format (DSV8, LENEX, SDIF, ...).
///
/// Contract for implementations:
///
/// - **Never panic on arbitrary input.** Every problem is reported as a
///   [`Diagnostic`]; fuzz tests should prove this.
/// - **Zero-copy:** `input` must be UTF-8 text (for legacy encodings, decode
///   first with [`common::decode_input`] and pass the decoded bytes). The
///   returned report borrows from `input`; nothing is copied per field.
/// - **Single pass** over the input bytes. The hot loop must not allocate per
///   record beyond growing the output arenas.
/// - **Lenient mode** (`options.strict == false`): return `Ok` with a
///   best-effort [`Meet`] plus all diagnostics collected.
/// - **Strict mode**: return `Err(ParseError)` on the first error-severity
///   diagnostic, carrying everything collected so far.
pub trait Codec {
    fn name(&self) -> &'static str;

    /// Parse UTF-8 input bytes into a meet plus diagnostics. The report
    /// borrows from `input`.
    ///
    /// # Errors
    /// Returns `Err` in strict mode when an error-severity diagnostic occurs,
    /// or when `input` is not valid UTF-8 (decode legacy encodings first).
    fn parse<'a>(
        &self,
        input: &'a [u8],
        options: &ParseOptions,
    ) -> Result<ParseReport<'a>, ParseError>;
}
