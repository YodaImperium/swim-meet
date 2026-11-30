//! SDIF — the fixed-width line format used by US Swimming. Not implemented yet.

use super::{Codec, ParseOptions, ParseReport};
use crate::diagnostics::ParseError;

pub struct Sdif;

impl Codec for Sdif {
    fn name(&self) -> &'static str {
        "SDIF"
    }

    fn parse(&self, _input: &[u8], _options: &ParseOptions) -> Result<ParseReport, ParseError> {
        todo!("SDIF codec not implemented yet")
    }
}
