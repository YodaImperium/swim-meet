use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use meet_core::codecs::common::decode_input;
use meet_core::codecs::dsv8::Dsv8;
use meet_core::codecs::{Codec, ParseOptions, ParseReport, SourceEncoding};
use meet_core::diagnostics::Severity;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err:#}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<ExitCode> {
    let mut strict = false;
    let mut verbose = false;
    let mut path: Option<PathBuf> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--strict" => strict = true,
            "-v" | "--verbose" => verbose = true,
            "-h" | "--help" => {
                usage();
                return Ok(ExitCode::SUCCESS);
            }
            _ if path.is_none() => path = Some(PathBuf::from(arg)),
            _ => bail!("unexpected argument {arg:?}"),
        }
    }
    let Some(path) = path else {
        usage();
        bail!("missing file path");
    };

    let bytes = std::fs::read(&path).with_context(|| format!("cannot read {}", path.display()))?;
    let codec = detect_codec(&path, &bytes)?;
    let options = ParseOptions {
        strict,
        ..Default::default()
    };
    // Decode legacy encodings first; the report then borrows from `text`
    // (zero-copy for UTF-8 files, which is what DSV Standard 8 mandates).
    let text = decode_input(&bytes, SourceEncoding::Auto);

    match codec.parse(text.as_bytes(), &options) {
        Ok(report) => {
            print_report(&path, &bytes, &report, verbose);
            let has_errors = report
                .diagnostics
                .iter()
                .any(|d| d.severity == Severity::Error);
            Ok(ExitCode::from(u8::from(has_errors)))
        }
        Err(err) => {
            eprintln!("parse failed: {err}");
            for d in &err.diagnostics {
                eprintln!(
                    "  {} {} at {}:{}: {}",
                    d.severity, d.code, d.line, d.column, d.message
                );
            }
            Ok(ExitCode::from(1))
        }
    }
}

fn usage() {
    eprintln!("usage: meet-cli [--strict] [-v|--verbose] <file.dsv>");
    eprintln!("  parses a DSV meet file, prints a summary and one line per diagnostic");
    eprintln!("  -v additionally prints the offending source line under each diagnostic");
    eprintln!("  exit codes: 0 = ok, 1 = parse errors, 2 = usage/io error");
}

fn detect_codec(path: &Path, bytes: &[u8]) -> Result<&'static dyn Codec> {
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
    bail!(
        "unrecognized format (extension .{ext}, first line starts with {:?}); only DSV is supported for now",
        String::from_utf8_lossy(&first_line[..first_line.len().min(40)])
    );
}

fn print_report(path: &Path, bytes: &[u8], report: &ParseReport<'_>, verbose: bool) {
    let meet = &report.meet;
    println!("file:   {}", path.display());
    println!(
        "meet:   {}",
        if meet.name.is_empty() {
            "(name not parsed yet)".to_string()
        } else {
            meet.name.to_string()
        }
    );
    println!(
        "counts: {} clubs, {} athletes, {} sessions, {} entries, {} results",
        meet.clubs.len(),
        meet.athletes.len(),
        meet.sessions.len(),
        meet.entries.len(),
        meet.results.len()
    );
    for club in &meet.clubs {
        let nation = std::str::from_utf8(&club.nation).unwrap_or("???");
        println!("  club {} ({}): {}", club.code, nation, club.name);
    }

    let errors = report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    let warnings = report
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .count();
    println!("diagnostics: {errors} error(s), {warnings} warning(s)");

    let lines: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
    const MAX_SHOWN: usize = 20;
    for d in report.diagnostics.iter().take(MAX_SHOWN) {
        println!(
            "{} {} at {}:{}: {}",
            d.severity, d.code, d.line, d.column, d.message
        );
        if verbose {
            if let Some(raw) = lines.get(d.line.saturating_sub(1)) {
                let text = String::from_utf8_lossy(raw);
                println!("    {} | {}", d.line, text.trim_end_matches('\r'));
            }
        }
    }
    if report.diagnostics.len() > MAX_SHOWN {
        println!("    ... and {} more", report.diagnostics.len() - MAX_SHOWN);
    }
}
