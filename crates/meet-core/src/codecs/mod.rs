//! File-format codecs. Each supported format implements [`Codec`]; all of them
//! report problems through [`DiagnosticCollector`] and never panic on bad input.

pub mod common;
pub mod dsv8;
pub mod lenex;
pub mod sdif;

use crate::diagnostics::{Diagnostic, ParseError};
use crate::model::Meet;

/// How the raw file bytes are encoded before parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceEncoding {
    /// DSV files as produced by German meet software (the default).
    #[default]
    Windows1252,
    Utf8,
}

/// Knobs for a single parse run.
#[derive(Debug, Clone)]
pub struct ParseOptions {
    /// If true, abort with [`ParseError`] on the first error-severity
    /// diagnostic. If false (default), parse best-effort and return all
    /// diagnostics in the report.
    pub strict: bool,
    pub encoding: SourceEncoding,
    /// Cap on collected diagnostics, so garbage input cannot exhaust memory.
    pub max_diagnostics: usize,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            strict: false,
            encoding: SourceEncoding::default(),
            max_diagnostics: 1_000,
        }
    }
}

/// The output of a successful (possibly lenient) parse. Owns all of its data;
/// nothing borrows from the input buffer.
pub struct ParseReport {
    pub meet: Meet,
    pub diagnostics: Vec<Diagnostic>,
}

/// A meet file format (DSV8, LENEX, SDIF, ...).
///
/// Contract for implementations:
///
/// - **Never panic on arbitrary input.** Every problem is reported as a
///   [`Diagnostic`]; fuzz tests should prove this.
/// - **Single pass** over the input bytes. The hot loop must not allocate per
///   record beyond growing the output arenas.
/// - **Lenient mode** (`options.strict == false`): return `Ok` with a
///   best-effort [`Meet`] plus all diagnostics collected.
/// - **Strict mode**: return `Err(ParseError)` on the first error-severity
///   diagnostic, carrying everything collected so far.
pub trait Codec {
    fn name(&self) -> &'static str;

    /// Parse raw file bytes into a meet plus diagnostics.
    ///
    /// # Errors
    /// Returns `Err` in strict mode when an error-severity diagnostic occurs.
    fn parse(&self, input: &[u8], options: &ParseOptions) -> Result<ParseReport, ParseError>;
}
