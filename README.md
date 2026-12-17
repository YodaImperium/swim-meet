# swim-meet

Rust workspace for swim meet data: a parser core (`meet-core`), a CLI, and a gpui desktop GUI.

The main piece is the DSV8 parser in `crates/meet-core`: it parses the German
Swimming Federation's line-based format (all 4 list types, 39 record types)
straight from bytes, zero-copy — the returned `Meet` borrows all its text from
the input buffer, so parsing doesn't allocate per field.

## Results

Cross-parser benchmark on 142 real DSV files (19 MB, from another project's
test fixtures), best-of-N timing, x86_64:

| parser | throughput |
| --- | ---: |
| this parser, full parse (typed model) | 199.6 MiB/s |
| this parser, scan only | 1008 MiB/s |
| TypeScript `@schroeer-haren/dsv`, schema-free / typed | 82.8 / 21.7 MiB/s |
| Go `konrad2002/dsvparser` | 20.6 MiB/s, 37/142 files not supported |

So about 2.4x faster than the TS schema-free parser and ~9x faster than the
typed TS and Go parsers. On an 8 MiB synthetic meldeliste: ~170 MiB/s full
parse with 810 allocations total, scan-only ~800 MiB/s, decode ~15 GiB/s.

Raw data and charts: `bench/results/` (CSV + SVG). Full perf log, including
ideas I measured and rejected: `crates/meet-core/PERF.md`.

## Architecture

- `Codec::parse<'a>(&'a [u8], &ParseOptions) -> Result<ParseReport<'a>, ParseError>`.
  Input must be UTF-8; legacy Windows-1252 files are decoded by the caller
  (`decode_input`, zero-copy when the input is already UTF-8).
- Model fields are `Cow<'a, str>` borrowed from the input. `Cow` instead of
  plain `&'a str` because the GUI stores `Meet<'static>` in app state.
- Single pass over the input: memchr for line breaks, one byte loop per line
  for record type + `;`-separated fields, fn-pointer dispatch on the record
  keyword, FxHash lookup maps.
- All vecs/maps are pre-sized from a line-count pre-pass, so nothing reallocs
  or rehashes mid-parse.
- Bad input produces diagnostics (code + byte span + line:col), not panics.
  Lenient mode collects all of them; strict mode fails on the first error.
- 20 tests including garbage-input-never-panics; clippy pedantic is clean.

## Run

```bash
cargo test -p meet-core
cargo bench -p meet-core --bench parse_bench   # criterion benches
cargo run -p meet-cli -- crates/meet-core/fixtures/2025-01-04-Meppen-SVHaren-Me.dsv7
```

Cross-parser comparison harness (Rust vs TS vs Go, writes CSV that
`bench/plot.py` turns into SVG charts): see `bench/README.md`.

## Layout

```
crates/meet-core   # model + codecs (DSV8 complete, LENEX/SDIF stubs)
crates/meet-cli    # CLI
crates/meet-gui    # gpui-kit desktop app
bench/             # cross-parser benchmark harness + results
```
