//! Throughput benchmark for the DSV8 parser.
//!
//! Run with:  cargo bench -p meet-core
//! Scale the synthetic files with:  `SWIM_BENCH_MB=16 cargo bench -p meet-core`
//!
//! Real files: drop any .dsv/.dsv7/.dsv8 files into crates/meet-core/fixtures/
//! and they are benchmarked automatically as `dsv8_real_<filename>`.
//!
//! Each input is measured three ways (criterion reports GiB/s via throughput):
//! - `decode_only` : bytes -> text (encoding detection + validation)
//! - `scan_only`   : decode + line/record/field iteration, no model building
//! - `parse`       : full `Dsv8::parse` into the owned model

#![allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Counting allocator: lets the bench report allocations per parse, so
/// zero-copy work shows up directly instead of only in wall time.
struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

use criterion::{criterion_group, criterion_main, Criterion, Throughput};

use meet_core::codecs::common::{decode_input, Lines, Record};
use meet_core::codecs::dsv8::Dsv8;
use meet_core::codecs::{Codec, ParseOptions, SourceEncoding};

// ----- deterministic RNG ------------------------------------------------------

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed | 1)
    }
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

const LAST: &[&str] = &[
    "Müller", "Schmidt", "Schneider", "Fischer", "Weber", "Meyer", "Wagner", "Becker",
    "Hoffmann", "Schulz", "Koch", "Bauer", "Richter", "Klein", "Wolf", "Schröder", "Neumann",
    "Schwarz", "Zimmermann", "Braun", "Krüger", "Hofmann", "Lange", "Werner", "Schmitt",
    "Krause", "Meier", "Lehmann", "Schmid", "Schulze", "Timmermann", "Emsland", "Ruhrgebiet",
];
const FIRST: &[&str] = &[
    "Anna", "Ben", "Clara", "David", "Emma", "Finn", "Greta", "Henri", "Ida", "Jonas", "Karla",
    "Lukas", "Maja", "Nele", "Paul", "Rike", "Tom", "Ulla", "Volker", "Yara", "Zoe", "Mats",
    "Fiona", "Marie", "Anton", "Erik", "Tilda", "Malte",
];
const DISTANCES: &[u16] = &[25, 50, 100, 200, 400, 800, 1500];
const STROKES: &[&str] = &["F", "R", "B", "S", "L"];
const GENDERS: &[&str] = &["M", "W", "X"];

fn fmt_time(rng: &mut Rng) -> String {
    let millis = 15_000 + rng.below(300_000);
    let h = millis / 3_600_000;
    let m = (millis / 60_000) % 60;
    let s = (millis / 1_000) % 60;
    let hh = (millis / 10) % 100;
    format!("{h:02}:{m:02}:{s:02},{hh:02}")
}

fn person_name(rng: &mut Rng) -> String {
    format!("{}, {}", rng.pick(LAST), rng.pick(FIRST))
}

fn header(out: &mut Vec<u8>, listart: &str) {
    let _ = writeln!(out, "FORMAT:{listart};8;");
    let _ = writeln!(out, "ERZEUGER:BenchSoft;1.0;bench@example.org;");
    let _ = writeln!(out, "VERANSTALTUNG:Benchmark Meet;Duisburg;25;AUTOMATISCH;");
    for i in 1..=4u16 {
        let _ = writeln!(out, "ABSCHNITT:{i};0{i}.03.2026;0{i}:00;N;");
    }
}

fn events(out: &mut Vec<u8>, rng: &mut Rng, with_bestenliste: bool) {
    for nr in 1..=140u16 {
        let art = if nr % 3 == 0 { "E" } else { "V" };
        let abschnitt = 1 + rng.below(4);
        let anzahl = if nr % 17 == 0 { 4 } else { 1 };
        let dist = rng.pick(DISTANCES);
        let stroke = rng.pick(STROKES);
        let gender = rng.pick(GENDERS);
        if with_bestenliste {
            let _ = writeln!(
                out,
                "WETTKAMPF:{nr};{art};{abschnitt};{anzahl};{dist};{stroke};GL;{gender};SW;;;"
            );
        } else {
            let _ = writeln!(
                out,
                "WETTKAMPF:{nr};{art};{abschnitt};{anzahl};{dist};{stroke};GL;{gender};;;"
            );
        }
    }
}

/// A synthetic Vereinsmeldeliste of roughly `target` bytes.
fn gen_meldeliste(target: usize) -> Vec<u8> {
    let mut rng = Rng::new(0xD5A8 ^ 0xBEEF);
    let mut out = Vec::with_capacity(target + target / 4);
    header(&mut out, "Vereinsmeldeliste");
    events(&mut out, &mut rng, false);
    let _ = writeln!(out, "VEREIN:SV Synthetic;9999;17;GER;J;");
    let _ = writeln!(
        out,
        "ANSPRECHPARTNER:Muster, Heinz;Musterweg 1;12345;Duisburg;GER;0123/456;;heinz@example.org;"
    );
    for t in 1..=30u32 {
        let _ = writeln!(out, "TRAINER:{t};{}, M;", person_name(&mut rng));
    }
    for k in 1..=60u32 {
        let _ = writeln!(out, "KARIMELDUNG:{k};{};WKR;{}", person_name(&mut rng), rng.pick(GENDERS));
        for a in 1..=2u16 {
            let _ = writeln!(out, "KARIABSCHNITT:{k};{a};;");
        }
    }
    let mut ext: u32 = 1;
    let mut dsv: u32 = 100_000;
    while out.len() < target {
        let name = person_name(&mut rng);
        let gender = rng.pick(GENDERS);
        let jg = 2005 + rng.below(14);
        let trainer = 1 + rng.below(30);
        let _ = writeln!(
            out,
            "PNMELDUNG:{name};{dsv};{ext};{gender};{jg};;{trainer};GER;;;"
        );
        let starts = 4 + rng.below(5);
        // distinct Wettkampfnummern per athlete: no duplicate entries
        let base = 1 + rng.below(141 - starts);
        for s in 0..starts {
            let wk = base + s;
            let _ = writeln!(out, "STARTPN:{ext};{wk};{};", fmt_time(&mut rng));
        }
        if ext.is_multiple_of(50) {
            let relay_ext = 10_000 + ext;
            let _ = writeln!(out, "STMELDUNG:1;{relay_ext};JG;2004;2010;Team A;");
            let _ = writeln!(out, "STARTST:{relay_ext};{};{};", 1 + rng.below(140), fmt_time(&mut rng));
            for pos in 1..=4u32 {
                let _ = writeln!(out, "STAFFELPERSON:{relay_ext};{};{};{pos};", 1 + rng.below(140), ext - pos + 1);
            }
        }
        ext += 1;
        dsv += 1;
    }
    let _ = writeln!(out, "DATEIENDE");
    out
}

/// A synthetic Wettkampfergebnisliste of roughly `target` bytes.
fn gen_ergebnisliste(target: usize) -> Vec<u8> {
    let mut rng = Rng::new(0xD5A8 ^ 0xCAFE);
    let mut out = Vec::with_capacity(target + target / 4);
    header(&mut out, "WETTKAMPFERGEBNISLISTE");
    events(&mut out, &mut rng, true);
    for w in 1..=10u32 {
        let _ = writeln!(out, "WERTUNG:1;V;{w};JG;0;9999;;WERTUNG {w};");
    }
    for i in 0..40u32 {
        let _ = writeln!(
            out,
            "VEREIN:SV Synthetic {club};{kenn};{lsv};GER;",
            club = i + 1,
            kenn = 1000 + i,
            lsv = 1 + (i % 18)
        );
    }
    for s in 1..=4u16 {
        let _ = writeln!(out, "KAMPFGERICHT:{s};SPR;{};SV Synthetic 1;", person_name(&mut rng));
    }
    let mut ext: u32 = 1;
    let mut dsv: u32 = 200_000;
    while out.len() < target {
        let name = person_name(&mut rng);
        let gender = rng.pick(GENDERS);
        let jg = 2005 + rng.below(14);
        let club = 1 + rng.below(40);
        let starts = 1 + rng.below(6);
        for _ in 0..starts {
            let wk = 1 + rng.below(140);
            let wid = 1 + rng.below(10);
            let platz = 1 + rng.below(8);
            let _ = writeln!(
                out,
                "PNERGEBNIS:{wk};V;{wid};{platz};;{name};{dsv};{ext};{gender};{jg};;SV Synthetic {club};{kenn};{};;;;GER;;;",
                fmt_time(&mut rng),
                kenn = 1000 + club
            );
            let dist = rng.pick(DISTANCES);
            let _ = writeln!(out, "PNZWISCHENZEIT:{ext};{wk};V;{dist};{};", fmt_time(&mut rng));
            if rng.below(2) == 0 {
                let sign = if rng.below(10) == 0 { "-" } else { "+" };
                let _ = writeln!(out, "PNREAKTION:{ext};{wk};V;{sign};00:00:0{},00;", 1 + rng.below(9));
            }
        }
        if ext.is_multiple_of(40) {
            let relay_ext = 20_000 + ext;
            let _ = writeln!(
                out,
                "STERGEBNIS:{};E;1;1;;1;{relay_ext};SV Synthetic 1;1000;{};;;;",
                1 + rng.below(140),
                fmt_time(&mut rng)
            );
            for leg in 1..=4u32 {
                let _ = writeln!(
                    out,
                    "STAFFELPERSON:{relay_ext};{};E;{};{dsv};{leg};M;{jg};;GER;;;",
                    1 + rng.below(140),
                    person_name(&mut rng)
                );
                let _ = writeln!(
                    out,
                    "STZWISCHENZEIT:{relay_ext};{};E;{leg};100;{};",
                    1 + rng.below(140),
                    fmt_time(&mut rng)
                );
            }
        }
        ext += 1;
        dsv += 1;
    }
    let _ = writeln!(out, "DATEIENDE");
    out
}

// ----- benches ------------------------------------------------------------------

/// Decode bytes to text only.
fn bench_decode(bytes: &[u8]) -> usize {
    decode_input(bytes, SourceEncoding::Auto).len()
}

/// Decode + iterate lines, record types and fields; no model building.
fn bench_scan(bytes: &[u8]) -> usize {
    let text = decode_input(bytes, SourceEncoding::Auto);
    let input = text.as_bytes();
    let mut n = 0usize;
    for (_off, line) in Lines::new(input) {
        if let Some((_rt, fields)) = Record::new(line).split() {
            n += 1 + fields.count();
        }
    }
    n
}

fn bench_input(c: &mut Criterion, name: &str, bytes: &[u8]) {
    let mut group = c.benchmark_group(name);
    group.throughput(Throughput::Bytes(bytes.len() as u64));
    group.warm_up_time(Duration::from_secs(1));
    group.measurement_time(Duration::from_secs(3));
    group.bench_function("decode_only", |b| {
        b.iter(|| black_box(bench_decode(black_box(bytes))));
    });
    group.bench_function("scan_only", |b| {
        b.iter(|| black_box(bench_scan(black_box(bytes))));
    });
    group.bench_function("parse", |b| {
        let options = ParseOptions::default();
        b.iter(|| black_box(Dsv8.parse(black_box(bytes), black_box(&options))));
    });
    group.finish();

    // One un-timed parse to count allocations (zero-copy check).
    let c0 = ALLOC_COUNT.load(Ordering::Relaxed);
    let b0 = ALLOC_BYTES.load(Ordering::Relaxed);
    let report = Dsv8
        .parse(bytes, &ParseOptions::default())
        .expect("synthetic input parses");
    let allocs = ALLOC_COUNT.load(Ordering::Relaxed) - c0;
    let alloc_bytes = ALLOC_BYTES.load(Ordering::Relaxed) - b0;
    eprintln!(
        "{name}: {} bytes ({:.2} MiB), parse = {allocs} allocations ({alloc_bytes} bytes), \
         {} clubs / {} athletes / {} entries / {} results",
        bytes.len(),
        bytes.len() as f64 / 1_048_576.0,
        report.meet.clubs.len(),
        report.meet.athletes.len(),
        report.meet.entries.len(),
        report.meet.results.len(),
    );
}

fn parse_bench(c: &mut Criterion) {
    let mb: usize = std::env::var("SWIM_BENCH_MB")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let target = mb * 1_048_576;

    bench_input(c, "dsv8_meldeliste_synth", &gen_meldeliste(target));
    bench_input(c, "dsv8_ergebnisliste_synth", &gen_ergebnisliste(target));

    // Real files: anything dropped into crates/meet-core/fixtures/.
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/fixtures");
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut files: Vec<_> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                matches!(
                    p.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref(),
                    Some("dsv" | "dsv7" | "dsv8" | "dsv8z")
                )
            })
            .collect();
        files.sort();
        for path in files {
            if let Ok(bytes) = std::fs::read(&path) {
                let name = format!(
                    "dsv8_real_{}",
                    path.file_name().and_then(|n| n.to_str()).unwrap_or("file")
                );
                bench_input(c, &name, &bytes);
            }
        }
    }
}

criterion_group!(benches, parse_bench);
criterion_main!(benches);
