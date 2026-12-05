//! The Import module: pick a meet file via the OS dialog or drag & drop it
//! onto the window, parse it with the matching codec from meet-core, load the
//! result into the app, and show what was parsed plus any diagnostics.
//!
//! meet-core's parsers are WIP (LENEX/SDIF are still `todo!()`), so parsing
//! goes through [`parse_safely`]: a panicking codec becomes a friendly
//! "not implemented yet" outcome instead of crashing the app.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use gpui_kit::component::Disableable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::switch::Switch;
use gpui_kit::{AnyElement, Context, div, prelude::*, px, rgb};
use meet_core::codecs::dsv8::Dsv8;
use meet_core::codecs::lenex::Lenex;
use meet_core::codecs::sdif::Sdif;
use meet_core::codecs::{Codec, ParseReport};
use meet_core::diagnostics::{Diagnostic, ParseError, Severity};
use meet_core::model::Meet;
use meet_core::{ParseOptions, SourceEncoding};

use crate::app::SwimMeetApp;
use crate::modules::ModuleId;
use crate::theme;

/// Options the user can set on the Import screen; mapped to
/// [`meet_core::ParseOptions`] when a file is parsed.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImportOptions {
    pub encoding: SourceEncoding,
    pub strict: bool,
}

impl ImportOptions {
    pub fn to_parse_options(self) -> ParseOptions {
        ParseOptions {
            strict: self.strict,
            encoding: self.encoding,
            max_diagnostics: 1_000,
        }
    }
}

/// What happened during the last import attempt.
pub struct ImportOutcome {
    pub path: PathBuf,
    pub codec: &'static str,
    pub size: usize,
    pub status: ImportStatus,
    pub diagnostics: Vec<Diagnostic>,
}

pub enum ImportStatus {
    /// Parsed (lenient mode): counts of clubs/athletes/sessions/entries/results.
    Ok {
        counts: (usize, usize, usize, usize, usize),
    },
    /// File could not be read, format unsupported, parser panicked (WIP), or
    /// strict parse failed.
    Failed(String),
}

impl ImportOutcome {
    pub(crate) fn from_report(
        path: PathBuf,
        size: usize,
        codec: &'static str,
        report: ParseReport,
    ) -> (Self, Option<Meet>) {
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
            codec,
            size,
            status: ImportStatus::Ok { counts },
            diagnostics,
        };
        (outcome, Some(meet))
    }

    pub(crate) fn from_error(
        path: PathBuf,
        size: usize,
        codec: &'static str,
        err: ParseError,
    ) -> Self {
        Self {
            path,
            codec,
            size,
            status: ImportStatus::Failed(err.to_string()),
            diagnostics: err.diagnostics,
        }
    }

    pub(crate) fn failed(path: PathBuf, codec: &'static str, message: String) -> Self {
        Self {
            path,
            codec,
            size: 0,
            status: ImportStatus::Failed(message),
            diagnostics: Vec::new(),
        }
    }
}

/// Pick the codec for a file: by extension, or by the `FORMAT:` first line
/// that every DSV file starts with.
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
    if matches!(ext.as_str(), "lef" | "lxf") {
        return Ok(&Lenex);
    }
    if ext == "sdif" {
        return Ok(&Sdif);
    }
    Err(format!(
        "unrecognized format (extension .{ext}); supported: .dsv/.dsv7/.dsv8, .lef/.lxf, .sdif"
    ))
}

/// The result of running a codec over some input, never panicking.
pub enum ParseAttempt {
    Ok(ParseReport),
    /// Strict-mode parse failure carrying the collected diagnostics.
    Failed(ParseError),
    /// The codec panicked — expected while meet-core's parsers are WIP.
    Panicked,
}

/// Run `codec` over `bytes`, converting a panic (WIP `todo!()` parsers) into
/// [`ParseAttempt::Panicked`] instead of crashing the GUI.
pub fn parse_safely(codec: &dyn Codec, bytes: &[u8], options: &ParseOptions) -> ParseAttempt {
    match catch_unwind(AssertUnwindSafe(|| codec.parse(bytes, options))) {
        Ok(Ok(report)) => ParseAttempt::Ok(report),
        Ok(Err(err)) => ParseAttempt::Failed(err),
        Err(_) => ParseAttempt::Panicked,
    }
}

/// The Import module body: file picker button, parse options, and the outcome
/// of the last import.
const MAX_SHOWN: usize = 100;

pub fn view(app: &SwimMeetApp, cx: &mut Context<SwimMeetApp>) -> AnyElement {
    let options = *app.import_options();

    let mut col = div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("Load a meet file (DSV7/DSV8, LENEX .lef/.lxf, SDIF) — via the file picker or by dragging it onto the window. LENEX/SDIF parsers are still WIP in meet-core."),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_3()
                .child(
                    Button::new("choose-file")
                        .label("Choose file...")
                        .primary()
                        .disabled(app.import_busy())
                        .on_click(cx.listener(|app, _event, _window, cx| app.start_import(cx))),
                )
                .child(
                    Switch::new("import-strict")
                        .checked(options.strict)
                        .label("Strict mode")
                        .on_click(cx.listener(|app, checked: &bool, _window, _cx| {
                            app.import_options_mut().strict = *checked;
                        })),
                )
                .child(
                    Switch::new("import-utf8")
                        .checked(matches!(options.encoding, SourceEncoding::Utf8))
                        .label("UTF-8 (off = Windows-1252)")
                        .on_click(cx.listener(|app, checked: &bool, _window, _cx| {
                            app.import_options_mut().encoding = if *checked {
                                SourceEncoding::Utf8
                            } else {
                                SourceEncoding::Windows1252
                            };
                        })),
                ),
        );

    if app.import_busy() {
        col = col.child(
            div()
                .text_sm()
                .text_color(rgb(theme::MUTED))
                .child("Parsing..."),
        );
    }

    if let Some(outcome) = app.import_outcome() {
        col = col.child(outcome_view(app, outcome, cx));
    }

    col.into_any_element()
}

fn outcome_view(
    app: &SwimMeetApp,
    outcome: &ImportOutcome,
    cx: &mut Context<SwimMeetApp>,
) -> AnyElement {
    let mut col = div().flex().flex_col().gap_3();

    col = col.child(div().text_sm().child(format!(
        "{} — {} ({} bytes)",
        outcome.path.display(),
        outcome.codec,
        outcome.size
    )));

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
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .gap_3()
                    .child(
                        Button::new("reparse")
                            .label("Parse again")
                            .on_click(cx.listener(|app, _event, _window, cx| {
                                let path = app.import_outcome().map(|o| o.path.clone());
                                if let Some(path) = path {
                                    app.import_file(path, cx);
                                }
                            })),
                    )
                    .child(
                        Button::new("open-meet")
                            .label("Open meet")
                            .primary()
                            .on_click(cx.listener(|app, _event, _window, _cx| {
                                app.open_module(ModuleId::MeetInfo);
                            })),
                    ),
            );
            if let Some(meet) = app.meet()
                && !meet.clubs.is_empty()
            {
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

    col = col.child(diagnostics_view(outcome));

    col.into_any_element()
}

/// The diagnostics of an import outcome: a summary line plus a scrollable,
/// color-coded list (capped at [`MAX_SHOWN`] rows).
fn diagnostics_view(outcome: &ImportOutcome) -> AnyElement {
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
    let mut col =
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_sm().text_color(rgb(theme::MUTED)).child(format!(
                "diagnostics: {errors} error(s), {warnings} warning(s)"
            )));

    if !outcome.diagnostics.is_empty() {
        let rows = outcome.diagnostics.iter().take(MAX_SHOWN).map(|d| {
            let color = match d.severity {
                Severity::Error => theme::ERROR,
                Severity::Warning => theme::WARNING,
                Severity::Info => theme::MUTED,
            };
            div().text_xs().text_color(rgb(color)).child(d.to_string())
        });
        col = col.child(
            div()
                .id("diagnostics-scroll")
                .h(px(280.0))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap_1()
                .children(rows),
        );
        if outcome.diagnostics.len() > MAX_SHOWN {
            col = col.child(div().text_xs().text_color(rgb(theme::MUTED)).child(format!(
                "... and {} more",
                outcome.diagnostics.len() - MAX_SHOWN
            )));
        }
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

    #[test]
    fn detects_lenex_and_sdif_by_extension() {
        assert_eq!(
            detect_codec(Path::new("meet.lef"), b"").unwrap().name(),
            "LENEX"
        );
        assert_eq!(
            detect_codec(Path::new("meet.lxf"), b"").unwrap().name(),
            "LENEX"
        );
        assert_eq!(
            detect_codec(Path::new("meet.sdif"), b"").unwrap().name(),
            "SDIF"
        );
        assert!(detect_codec(Path::new("meet.txt"), b"hello").is_err());
    }

    #[test]
    fn wip_codec_panic_is_caught_not_fatal() {
        // LENEX/SDIF are todo!() in meet-core right now; parse_safely must
        // report Panicked instead of unwinding through the GUI.
        match parse_safely(&Lenex, b"<lenex/>", &ParseOptions::default()) {
            ParseAttempt::Panicked => {}
            other => panic!(
                "expected Panicked, got {}",
                match other {
                    ParseAttempt::Ok(_) => "Ok",
                    ParseAttempt::Failed(_) => "Failed",
                    ParseAttempt::Panicked => "Panicked",
                }
            ),
        }
    }
}
