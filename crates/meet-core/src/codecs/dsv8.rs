//! DSV8 — the line-based format of the Deutscher Schwimm-Verband.
//!
//! Each line starts with a 3-byte record type; fields within a line are
//! fixed-width. The struct below is the intended shape of the parser; the
//! `todo!()`s are the parts left to implement.

// Frame only — these go away as the parser is implemented.
#![allow(dead_code, unused_imports, unused_variables, unused_mut)]

use super::common::{self, Lines};
use super::{Codec, ParseOptions, ParseReport};
use crate::diagnostics::{DiagnosticCollector, ParseError, Severity, Span};

/// The DSV8 codec.
pub struct Dsv8;

impl Codec for Dsv8 {
    fn name(&self) -> &'static str {
        "DSV8"
    }

    fn parse(&self, input: &[u8], options: &ParseOptions) -> Result<ParseReport, ParseError> {
        // 1. decode bytes -> text via common::decode_input(input, options.encoding)
        // 2. build a DiagnosticCollector over the decoded text
        // 3. run Parser::run, handing it the text, options and collector
        todo!()
    }
}

/// Scan state for one parse run: owns the decoded input slice, the position,
/// the diagnostics collector, and the arenas under construction.
struct Parser<'a> {
    input: &'a str,
    options: &'a ParseOptions,
    diags: DiagnosticCollector,
    // arenas / intermediate record storage for the Meet under construction
}

impl<'a> Parser<'a> {
    fn run(mut self) -> Result<ParseReport, ParseError> {
        // while let Some((offset, line)) = self.next_line() {
        //     self.dispatch(offset, line);
        // }
        // self.finish()
        todo!()
    }

    fn next_line(&mut self) -> Option<(usize, &'a [u8])> {
        // TODO: delegate to common::Lines over self.input.as_bytes()
        todo!()
    }

    /// Dispatch on the 3-byte record-type prefix at the start of each line.
    /// Each record type gets its own handler that slices the fixed-width
    /// fields out of `line` and records data into the arenas.
    fn dispatch(&mut self, offset: usize, line: &'a [u8]) {
        todo!()
    }

    /// Resolve cross-references (entry -> athlete -> club), build the final
    /// `Meet`, and enforce strict mode (first error-severity diagnostic
    /// becomes `Err(ParseError)`).
    fn finish(self) -> Result<ParseReport, ParseError> {
        todo!()
    }
}
