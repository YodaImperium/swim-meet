//! The Import module: pick a meet file via the OS dialog, parse it with the
//! matching codec from meet-core, load the result into the app, and show
//! what was parsed plus any diagnostics.

use std::path::{Path, PathBuf};

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::{AnyElement, Context, div, prelude::*, rgb};
use meet_core::codecs::dsv8::Dsv8;
use meet_core::codecs::{Codec, ParseReport};
use meet_core::diagnostics::{Diagnostic, ParseError, Severity};
use meet_core::model::Meet;

use crate::app::SwimMeetApp;
use crate::theme;

/// What happened during the last import attempt.
pub struct ImportOutcome {
    pub path: PathBuf,
    pub size: usize,
    pub status: ImportStatus,
    pub diagnostics: Vec<Diagnostic>,
}

pub enum ImportStatus {
    /// Parsed (lenient mode): counts of clubs/athletes/sessions/entries/results.
    Ok {
        counts: (usize, usize, usize, usize, usize),
    },
    /// File could not be read, format unsupported, or strict parse failed.
    Failed(String),
}

impl ImportOutcome {
    pub(crate) fn from_report(path: PathBuf, size: usize, report: ParseReport) -> (Self, Option<Meet>) {
        let ParseReport { meet, diagnostics } = report;
        let counts = (
            meet.clubs.len(),
            meet.athletes.len(),
            meet.sessions.len(),
            meet.entries.len(),
            meet.results.len(),
        );
        let outcome = Self {
            path,
            size,
            status: ImportStatus::Ok { counts },
            diagnostics,
        };
        (outcome, Some(meet))
    }

    pub(crate) fn from_error(path: PathBuf, size: usize, err: ParseError) -> Self {
        Self {
            path,
            size,
            status: ImportStatus::Failed(err.to_string()),
            diagnostics: err.diagnostics,
        }
    }

    pub(crate) fn failed(path: PathBuf, message: String) -> Self {
        Self {
            path,
            size: 0,
            status: ImportStatus::Failed(message),
            diagnostics: Vec::new(),
        }
    }
}

/// Pick the codec for a file: by extension, or by the `FORMAT:` first line
/// that every DSV file starts with. Only DSV is supported for now.
pub fn detect_codec(path: &Path, bytes: &[u8]) -> Result<&'static dyn Codec, String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let first_line = bytes
        .split(|&b| b == b'\n')
        .find(|l| !l.trim_ascii().is_empty())
        .unwrap_or(&[]);
    if matches!(ext.as_str(), "dsv" | "dsv7" | "dsv8") || first_line.starts_with(b"FORMAT:") {
        return Ok(&Dsv8);
    }
    Err(format!(
        "unrecognized format (extension .{ext}); only DSV is supported for now"
    ))
}

/// The Import module body: file picker button plus the outcome of the last import.
const MAX_SHOWN: usize = 100;

pub fn view(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let mut col = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("Load a DSV meet file (DSV7/DSV8) and inspect what was parsed."),
        )
        .child(
            Button::new("choose-file")
                .label("Choose file...")
                .primary()
                .on_click(cx.listener(|app, _event, _window, cx| app.start_import(cx))),
        );

    if app.import_busy() {
        col = col.child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("Waiting for file picker..."),
        );
    }

    if let Some(outcome) = app.import_outcome() {
        col = col.child(outcome_view(app, outcome));
    }

    col.into_any_element()
}

fn outcome_view(app: &SwimMeetApp, outcome: &ImportOutcome) -> AnyElement {
    let mut col = div().flex().flex_col().gap_3();

    col = col.child(
        div()
            .text_sm()
            .child(format!("{} ({} bytes)", outcome.path.display(), outcome.size)),
    );

    match &outcome.status {
        ImportStatus::Ok { counts } => {
            let (clubs, athletes, sessions, entries, results) = *counts;
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::ACCENT_A))
                    .child(format!(
                        "parsed: {clubs} clubs, {athletes} athletes, {sessions} sessions, {entries} entries, {results} results"
                    )),
            );
            if let Some(meet) = app.meet()
                && !meet.clubs.is_empty() {
                    col = col.child(
                        div()
                            .text_sm()
                            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                            .child("Clubs:"),
                    );
                    for club in &meet.clubs {
                        let nation = std::str::from_utf8(&club.nation).unwrap_or("???");
                        col = col.child(
                            div()
                                .text_sm()
                                .text_color(rgb(theme::MUTED))
                                .child(format!("  {} ({}): {}", club.code, nation, club.name)),
                        );
                    }
                }
        }
        ImportStatus::Failed(msg) => {
            col = col.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::ERROR))
                    .child(format!("failed: {msg}")),
            );
        }
    }

    let errors = outcome
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warnings = outcome
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count();
    col = col.child(
        div()
            .text_sm()
            .text_color(rgb(theme::MUTED))
            .child(format!("diagnostics: {errors} error(s), {warnings} warning(s)")),
    );

    for d in outcome.diagnostics.iter().take(MAX_SHOWN) {
        let color = match d.severity {
            Severity::Error => theme::ERROR,
            Severity::Warning => theme::WARNING,
            Severity::Info => theme::MUTED,
        };
        col = col.child(
            div()
                .text_xs()
                .text_color(rgb(color))
                .child(d.to_string()),
        );
    }
    if outcome.diagnostics.len() > MAX_SHOWN {
        col = col.child(
            div()
                .text_xs()
                .text_color(rgb(theme::MUTED))
                .child(format!("... and {} more", outcome.diagnostics.len() - MAX_SHOWN)),
        );
    }

    col.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_parses_dsv_fixture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../meet-core/fixtures/2025-01-04-Meppen-SVHaren-Me.dsv7");
        let bytes = std::fs::read(&path).unwrap();
        let codec = detect_codec(&path, &bytes).unwrap();
        let report = codec
            .parse(&bytes, &meet_core::ParseOptions::default())
            .unwrap();
        assert_eq!(report.meet.clubs.len(), 1);
        assert!(!report.diagnostics.is_empty());
    }
}
