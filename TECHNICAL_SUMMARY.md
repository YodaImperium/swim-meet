# Technical summary — zero-copy DSV8 parser (swim-meet)

Self-contained brief for drafting a CV / portfolio text. All numbers are
reproducible (commands at the end). Full decision log with every experiment,
including rejected ones: `crates/meet-core/PERF.md`. Cross-parser benchmark
docs: `bench/README.md`.

## Project

`swim-meet` is a Rust workspace for German swimming meet data:

- `crates/meet-core` — format codecs + domain model (`src/model.rs`, `src/codecs/`)
- `crates/meet-cli` — CLI that parses a file and prints a summary
- `crates/meet-gui` — gpui desktop app consuming the parsed `Meet`

The core piece built here: a **parser for DSV Standard 8** (`DSV_Standard_8_*.pdf`,
52-page German spec at repo root), the Deutscher Schwimm-Verband's exchange
format for meet entries/results. It parses all 4 list types
(Wettkampfdefinitionsliste, Vereinsmeldeliste, Vereinsergebnisliste,
Wettkampfergebnisliste) and all 39 record types with positional `;`-separated
fields (`RECORDTYPE:field;field;...`, CRLF, `DATEIENDE` terminator, `(* comments *)`).

Design goals: **zero-copy byte-level parsing** (the returned model borrows from
the input buffer), never panic on arbitrary input, lenient mode that collects
all diagnostics vs strict mode that fails on the first error.

## Architecture

- `Codec::parse<'a>(&'a [u8], &ParseOptions) -> Result<ParseReport<'a>, ParseError>`
  (`crates/meet-core/src/codecs/mod.rs`). Input must be UTF-8 (BOM stripped);
  legacy Windows-1252 `.dsv7` files are decoded caller-side via
  `decode_input(.., SourceEncoding::Auto)` — zero-copy borrow when valid UTF-8.
- Model (`src/model.rs`, ~340 lines): `Meet<'a>` with clubs, athletes, relays,
  events, sessions, entries, results, splits, officials… Every text field is
  `Cow<'a, str>`, filled with `Cow::Borrowed` slices of the input — zero
  copies per field. (`Cow` instead of plain `&'a str` because the GUI stores
  `Meet<'static>` in app state, which a self-referential struct cannot express.)
- Parser (`src/codecs/dsv8.rs` + `dsv8/{handlers,records,results}.rs`, ~3,800
  lines total incl. tests): single pass over the input. `Lines` iterator
  (SIMD `memchr` for `\n`), `Record::split`/`Fields` as one manual byte loop
  per line. Dispatch is one fn-pointer `match` on the record keyword plus a
  per-list-type `ALLOWED` bitmask. Diagnostics (`src/diagnostics.rs`) carry
  code/span/line/column; the line-offset table is computed lazily only when a
  diagnostic is emitted; messages are built via closures only when under the
  diagnostic cap.
- LENEX/SDIF codecs exist as stubs; DSV8 is the complete one.
- Quality gates: 20 unit tests (real fixture, spec examples, error cases,
  garbage-input-never-panics), clippy pedantic clean, workspace builds.

## Performance work (all measured; details in PERF.md)

Key decisions, each with measurements:

1. Zero-copy `Cow::Borrowed` model — removed ~all per-field `String` allocs
   (6.4 KB real file: 90 allocs total).
2. Manual byte-loop line/field iterators beat 3-pass memchr (7.26 vs 7.73 ms
   per 8 MiB) and beat memchr2-fusion (9.43 ms, rejected — `:` occurs inside
   time values).
3. FxHash for all lookup maps; fn-pointer dispatch.
4. Pre-sizing pre-pass (one `memchr_iter('\n')` count) sizes all arenas and
   maps up front — no rehash/realloc during parse: 40,149 → 810 allocations
   per 8 MiB synthetic parse.
5. Inline `nationalities: [Option<[u8;3]>; 3]` (was `Vec` — 1 alloc per athlete).
6. `HashMap::entry` instead of `get`+`insert` on hot upserts (hash key once).
7. Diagnostics messages are closures — no `format!` allocation when the cap
   drops the entry (was ~7% of parse time on duplicate-heavy input).

Profiling method: macOS `sample` on a parse loop + targeted A/B probes
(min-of-10 in-process, reliable on a noisy machine). This showed the
remaining time is diffuse per-record work (entry-map probes ~20%, field
parsing, scanning) — no single flaw left. Rejected by measurement: sorted-Vec
+ binary search instead of hashmaps (13.1 vs 2.9 ms at 208k entries),
first-byte dispatch bucketing (no gain).

## Results

Criterion bench (`cargo bench -p meet-core --bench parse_bench`, 8 MiB
synthetic files, this machine): parse ~170 MiB/s (meldeliste), ~138 MiB/s
(ergebnisliste), scan-only ~800 MiB/s, decode-only ~15–17 GiB/s; 810
allocations per 8 MiB parse. Session progress: meldeliste parse went
~102 → ~170 MiB/s (+67%) while allocations dropped 40,149 → 810.

Cross-parser comparison (`bench/`, 142 real `.dsv` fixture files, 19.1 MB, from
the sibling TypeScript project `@schroeer-haren/dsv` and the Go project
`konrad2002/dsvparser`; all sides best-of-N, CSV + SVG in `bench/results/`):

| parser                     | aggregate throughput | notes                          |
| -------------------------- | -------------------: | ------------------------------ |
| meet-core scan (Rust)      |           1008 MiB/s | line/record/field iteration    |
| **meet-core parse (Rust)** |         **199.6 MiB/s** | full model, zero-copy, 215,865 allocs |
| dsv-ts schema-free (TS)    |             82.8 MiB/s | `parseDsv`                     |
| dsv-ts typed (TS)         |             21.7 MiB/s | typed parser per list type    |
| dsv-go (Go)               |             20.6 MiB/s | 8.7M mallocs; 37/142 files unsupported |

=> Rust parser is **~2.4x faster than the TS schema-free parser, ~9.2x the TS
typed parser, and ~9.7x the Go parser** on real meet files, while building a
full typed model with borrowed (zero-copy) text.

## Reproduce

```bash
cargo test -p meet-core                                        # 20 tests
cargo bench -p meet-core --bench parse_bench                   # criterion, 8 MiB synth
SWIM_BENCH_MB=64 cargo bench -p meet-core --bench parse_bench   # bigger
cargo bench -p meet-core --bench compare_bench -- --dir <fixtures> --csv out.csv
cd bench && npm i && DSV_REPO=/path/to/dsv npx tsx run-ts-parse.ts --dir <fixtures> --csv out.csv
cd bench/go-runner && go run . --dir <fixtures> --csv ../results/comparison.csv   # Go parser
python3 bench/plot.py                                          # SVG charts + summary
```

## CV-ready bullets

- Implemented a complete zero-copy parser for DSV Standard 8 (German Swimming
  Federation, 52-page spec): 4 list types, 39 record types, ~3,800 lines of
  Rust with a borrowed-from-input model (`Cow<'a, str>` fields), strict/lenient
  diagnostics, panic-free on arbitrary input (20 tests, clippy pedantic clean).
- Profiled and optimized the hot path (SIMD line scan, single-pass byte-loop
  field iteration, FxHash maps, pre-sized arenas, single-hash upserts):
  8 MiB synthetic parse improved ~102 → ~170 MiB/s with allocations cut
  40,149 → 810; every design alternative measured and logged, including
  rejected ones.
- Built a reproducible cross-language benchmark harness (Rust vs TypeScript
  and Go DSV parsers on 142 real files, 19 MB; CSV + SVG output): Rust parser
  achieves 199.6 MiB/s aggregate — 2.4x the TS schema-free parser, 9.2x the
  TS typed parser, 9.7x the Go parser.
- Integrated the parser into a CLI and a gpui desktop GUI in the same workspace.
