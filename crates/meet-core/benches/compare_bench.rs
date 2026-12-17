//! Cross-parser comparison bench (meet-core / Rust side).
//!
//! Parses every `*.dsv*` file in a fixture directory and appends CSV rows to a
//! results file, so the Rust parser can be compared against the TypeScript
//! `@schroeer-haren/dsv` parser (see `bench/run-ts-parse.ts` + `bench/README.md`).
//!
//! Run:
//!   cargo bench -p meet-core --bench `compare_bench` -- \
//!       --dir /path/to/fixtures --csv bench/results/comparison.csv
//! (env fallbacks: `COMPARE_DIR`, `COMPARE_CSV`; default dir = this crate's fixtures/)
//!
//! For each file two rows are written: `meet-core-scan` (line/record/field
//! iteration only) and `meet-core-parse` (full `Dsv8::parse`, plus decode time
//! and allocation count). Timing is best-of-N with a minimum total time, so
//! small files get enough iterations.

#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::too_many_lines
)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use meet_core::codecs::common::{decode_input, Lines, Record};
use meet_core::codecs::dsv8::Dsv8;
use meet_core::codecs::{Codec, ParseOptions, SourceEncoding};

struct CountingAlloc;
static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

const HEADER: &str =
    "ts,parser,file,bytes,lines,decode_ms,best_ms,mib_s,allocs,diagnostics\n";

fn arg(name: &str) -> Option<String> {
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if a == name {
            return it.next();
        }
    }
    None
}

/// Best-of-N timing: at least 3 iterations and at least `min_total` per phase.
fn best_of<T>(mut f: impl FnMut() -> T, min_total: Duration) -> Duration {
    let mut best = Duration::MAX;
    let start = Instant::now();
    let mut n = 0u32;
    loop {
        let t = Instant::now();
        std::hint::black_box(f());
        let d = t.elapsed();
        if d < best {
            best = d;
        }
        n += 1;
        if n >= 3 && start.elapsed() >= min_total {
            break;
        }
    }
    best
}

fn main() {
    let dir = arg("--dir")
        .or_else(|| std::env::var("COMPARE_DIR").ok())
        .map_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures"), PathBuf::from);
    let csv = arg("--csv")
        .or_else(|| std::env::var("COMPARE_CSV").ok())
        .unwrap_or_else(|| "comparison.csv".to_string());
    let min_total = Duration::from_millis(
        arg("--min-ms")
            .and_then(|v| v.parse().ok())
            .unwrap_or(200),
    );

    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .expect("read fixture dir")
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            matches!(
                p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
                Some("dsv" | "dsv6" | "dsv7" | "dsv8" | "dsv8z")
            )
        })
        .collect();
    files.sort();
    eprintln!("{} fixture files in {}", files.len(), dir.display());

    let need_header = !std::path::Path::new(&csv).exists()
        || std::fs::metadata(&csv).map_or(true, |m| m.len() == 0);
    let mut out = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&csv)
        .expect("open csv");
    if need_header {
        out.write_all(HEADER.as_bytes()).unwrap();
    }
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();

    let options = ParseOptions::default();
    for path in &files {
        let bytes = std::fs::read(path).expect("read fixture");
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();

        // decode (the caller-side step for legacy encodings)
        let decode_ms = best_of(
            || std::hint::black_box(decode_input(std::hint::black_box(bytes.as_slice()), SourceEncoding::Auto)),
            min_total,
        )
        .as_secs_f64()
            * 1e3;
        let text = decode_input(&bytes, SourceEncoding::Auto);
        let input = text.as_bytes();
        let lines = memchr::memchr_iter(b'\n', input).count() + 1;

        // scan only
        let scan_ms = best_of(
            || {
                let mut n = 0usize;
                for (_off, line) in Lines::new(std::hint::black_box(input)) {
                    if let Some((_rt, fields)) = Record::new(line).split() {
                        n += 1 + fields.count();
                    }
                }
                n
            },
            min_total,
        )
        .as_secs_f64()
            * 1e3;

        // full parse (+ allocation count on a separate single run)
        let parse_ms = best_of(
            || std::hint::black_box(Dsv8.parse(std::hint::black_box(input), std::hint::black_box(&options))),
            min_total,
        )
        .as_secs_f64()
            * 1e3;
        let a0 = ALLOC_COUNT.load(Ordering::Relaxed);
        let report = Dsv8.parse(input, &options).expect("fixture parses");
        let allocs = ALLOC_COUNT.load(Ordering::Relaxed) - a0;
        let diags = report.diagnostics.len();

        let mib = bytes.len() as f64 / 1_048_576.0;
        writeln!(
            out,
            "{ts},meet-core-scan,{name},{},{lines},,{scan_ms:.4},{:.2},,",
            bytes.len(),
            mib / (scan_ms / 1e3)
        )
        .unwrap();
        writeln!(
            out,
            "{ts},meet-core-parse,{name},{},{lines},{decode_ms:.4},{parse_ms:.4},{:.2},{allocs},{diags}",
            bytes.len(),
            mib / (parse_ms / 1e3)
        )
        .unwrap();
        eprintln!(
            "{name}: {nbytes} bytes, scan {scan_ms:.2} ms, parse {parse_ms:.2} ms ({mibps:.0} MiB/s), {allocs} allocs, {diags} diags",
            nbytes = bytes.len(),
            mibps = mib / (parse_ms / 1e3)
        );
    }
    eprintln!("wrote {csv}");
}
