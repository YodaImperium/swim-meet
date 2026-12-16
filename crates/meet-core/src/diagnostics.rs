//! Shared diagnostics: span-annotated parse problems collected by every codec,
//! plus the fatal [`ParseError`] used in strict mode.

use std::fmt;

/// Byte range into the decoded input text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

impl Span {
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// How bad a [`Diagnostic`] is. Ordered: `Info < Warning < Error`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Severity::Info => "info",
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        f.write_str(s)
    }
}

/// A single parse problem (or note), anchored to a byte span of the input.
#[derive(Debug, Clone)]
pub struct Diagnostic {
    pub severity: Severity,
    pub span: Span,
    /// 1-based line number in the decoded input.
    pub line: usize,
    /// 1-based column (in bytes) in the decoded input.
    pub column: usize,
    /// Stable machine-readable code, e.g. `"DSV8_UNKNOWN_RECORD"`.
    pub code: &'static str,
    pub message: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} at {}:{} (bytes {}..{}): {}",
            self.severity,
            self.code,
            self.line,
            self.column,
            self.span.start,
            self.span.end,
            self.message
        )
    }
}

/// Collects diagnostics during a parse. Line starts are computed lazily with
/// `memchr` on the first diagnostic (clean parses never pay for the scan), so
/// converting any byte offset to line:column is a binary search.
pub struct DiagnosticCollector<'a> {
    input: &'a [u8],
    line_starts: std::cell::OnceCell<Vec<usize>>,
    diagnostics: Vec<Diagnostic>,
    max: usize,
    truncated: usize,
}

fn compute_line_starts(input: &[u8]) -> Vec<usize> {
    let mut line_starts = Vec::with_capacity(1024);
    line_starts.push(0);
    for pos in memchr::memchr_iter(b'\n', input) {
        line_starts.push(pos + 1);
    }
    line_starts
}

impl<'a> DiagnosticCollector<'a> {
    #[must_use]
    pub fn new(decoded_input: &'a [u8], max_diagnostics: usize) -> Self {
        Self {
            input: decoded_input,
            line_starts: std::cell::OnceCell::new(),
            diagnostics: Vec::new(),
            max: max_diagnostics,
            truncated: 0,
        }
    }

    /// Push a diagnostic. `message` is a closure so the (allocating) message
    /// is only built when there is still room under the cap — garbage input
    /// must not allocate per record.
    pub fn push(
        &mut self,
        severity: Severity,
        span: Span,
        code: &'static str,
        message: impl FnOnce() -> String,
    ) {
        if self.diagnostics.len() >= self.max {
            self.truncated += 1;
            return;
        }
        let (line, column) = self.line_col(span.start);
        self.diagnostics.push(Diagnostic {
            severity,
            span,
            line,
            column,
            code,
            message: message(),
        });
    }

    /// 1-based `(line, column)` for a byte offset into the decoded input.
    #[must_use]
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let line_starts = self
            .line_starts
            .get_or_init(|| compute_line_starts(self.input));
        let idx = line_starts.partition_point(|&start| start <= offset);
        (idx, offset - line_starts[idx - 1] + 1)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.diagnostics.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.diagnostics.is_empty()
    }

    #[must_use]
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }

    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.error_count() > 0
    }

    /// Number of diagnostics dropped because the cap was reached.
    #[must_use]
    pub fn truncated(&self) -> usize {
        self.truncated
    }

    pub fn iter(&self) -> impl Iterator<Item = &Diagnostic> {
        self.diagnostics.iter()
    }

    #[must_use]
    pub fn into_vec(self) -> Vec<Diagnostic> {
        self.diagnostics
    }
}

/// Fatal parse failure (strict mode): carries every diagnostic collected up to
/// and including the first error-severity one.
#[derive(Debug)]
pub struct ParseError {
    pub diagnostics: Vec<Diagnostic>,
}

impl ParseError {
    #[must_use]
    pub fn first_error(&self) -> Option<&Diagnostic> {
        self.diagnostics
            .iter()
            .find(|d| d.severity == Severity::Error)
    }

    #[must_use]
    pub fn error_count(&self) -> usize {
        self.diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count()
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.first_error() {
            Some(d) => write!(
                f,
                "parse failed with {} error(s); first: {}",
                self.error_count(),
                d
            ),
            None => write!(
                f,
                "parse failed with {} diagnostic(s)",
                self.diagnostics.len()
            ),
        }
    }
}

impl std::error::Error for ParseError {}
