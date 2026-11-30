//! LENEX — the XML format of the Ligue Européenne de Natation.
//! Will be implemented with `quick-xml`'s streaming reader. Not implemented yet.

use super::{Codec, ParseOptions, ParseReport};
use crate::diagnostics::ParseError;

pub struct Lenex;

impl Codec for Lenex {
    fn name(&self) -> &'static str {
        "LENEX"
    }

    fn parse(&self, _input: &[u8], _options: &ParseOptions) -> Result<ParseReport, ParseError> {
        todo!("LENEX codec not implemented yet")
    }
}
