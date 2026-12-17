# Cross-parser benchmark: meet-core (Rust) vs `@schroeer-haren/dsv` (TypeScript)

This directory benchmarks our zero-copy Rust DSV parser (`meet-core`) against
the TypeScript DSV library in the sibling repo (`/Users/philippbruhns/Documents/Projects/dsv`)
on the **same fixture files**, and saves the results as CSV + SVG so they can be
visualized and re-plotted anytime.

## What is measured

Per fixture file (`*.dsv*` in the fixture dir), four rows are written to
`results/comparison.csv`:

| parser               | what it does                                                            |
| -------------------- | ----------------------------------------------------------------------- |
| `meet-core-scan`     | Rust: line/record/field iteration only (no model building)            |
| `meet-core-parse`    | Rust: full `Dsv8::parse` into the borrowed model (+ decode, allocations) |
| `dsv-go`             | Go: `konrad2002/dsvparser` `Reader.Read()` (mallocs via `runtime.MemStats`) |
| `dsv-ts-schemafree`   | TS: `parseDsv` — record-level parse, no schema validation               |
| `dsv-ts-typed`       | TS: typed parser matching the file's `FORMAT` list type                  |

Coverage caveat: `dsvparser` (Go) implements only Wettkampfdefinitionsliste and
Wettkampfergebnisliste — Vereinsmeldeliste/-ergebnisliste files fail with
"nicht implementiert" and are recorded with `diagnostics = -1` (excluded from
charts and aggregates, counted in the `errors` column).

CSV schema (`results/comparison.csv`):

```
ts,parser,file,bytes,lines,decode_ms,best_ms,mib_s,allocs,diagnostics
```

- `best_ms` = best-of-N wall time (N chosen so each phase runs >= `--min-ms`,
  min 3 iterations) — best-of-N is robust on this noisy machine.
- `decode_ms` = bytes -> text (`decode_input(.., Auto)` on the Rust side,
  `readFileSync(path, 'utf8')` on the TS side, matching the dsv repo's own tests).
- `mib_s` = `bytes / best_ms`.
- `allocs` = heap allocations during one Rust parse (counting global allocator);
  empty for the TS side and the scan row.
- `diagnostics` = diagnostics emitted for the file.

## Fairness notes

- Both sides parse the same files in the same order, best-of-N, in one process.
- Encoding: the TS side decodes as UTF-8 (the dsv repo's own convention);
  Rust `Auto` uses UTF-8 when valid and Windows-1252 otherwise. `.dsv7` fixtures
  are mostly ASCII/UTF-8, so this rarely differs; `decode_ms` is reported
  separately so decode can be excluded from the comparison.
- The Rust `parse` builds a full typed model (like `dsv-ts-typed`); the fair
  apples-to-apples pair for the schema-free TS parse is `meet-core-scan`.
- The dsv repo is only **read** (its `src/` is imported directly); nothing in
  it is modified. `bench/node_modules` (tsx) is git-ignored.

## How to run

```bash
# Rust side (writes meet-core-scan / meet-core-parse rows):
cargo bench -p meet-core --bench compare_bench -- \
    --dir /Users/philippbruhns/Documents/Projects/dsv/test/fixtures/real \
    --csv bench/results/comparison.csv

# TypeScript side (writes dsv-ts-* rows):
cd bench && npm i
DSV_REPO=/Users/philippbruhns/Documents/Projects/dsv \
  npx tsx run-ts-parse.ts \
    --dir /Users/philippbruhns/Documents/Projects/dsv/test/fixtures/real \
    --csv results/comparison.csv

# Go side (writes dsv-go rows; go.mod `replace` points at the dsvparser clone):
cd bench/go-runner && go run . \
    --dir /Users/philippbruhns/Documents/Projects/dsv/test/fixtures/real \
    --csv ../results/comparison.csv

# Visualize (stdlib-only python):
python3 bench/plot.py            # reads bench/results/comparison.csv
# -> bench/results/throughput-by-file.svg, aggregate.svg, summary.csv + stdout table
```

Both runners append to the same CSV; delete `results/comparison.csv` to start a
fresh measurement. To use a different fixture set, point `--dir` at it (our own
`crates/meet-core/fixtures/` is the default for the Rust side).

## Current results

Latest run: 142 real fixture files (19.1 MB total) from
`dsv/test/fixtures/real`, Node v26.5.0 + Go 1.27.1 (x86_64) vs Rust 1.100
(release), best-of-N. Aggregate = total bytes / total best ms over successfully
parsed files (see `results/summary.csv`):

| parser             | aggregate MiB/s | total best ms | allocs    | errors | notes                     |
| ------------------ | --------------: | ------------: | --------: | -----: | ------------------------- |
| meet-core-scan     |          1008.0 |          18.9 | 0         | 0      | line/record/field iter   |
| meet-core-parse    |           199.6 |          95.6 | 215,865   | 0      | full model, zero-copy    |
| dsv-ts-schemafree  |            82.8 |         230.5 | —         | 0      | `parseDsv`               |
| dsv-go             |            20.6 |         891.3 | 8,695,390 | 37     | definitions+results only |
| dsv-ts-typed       |            21.7 |         877.6 | —         | 0      | typed parser per list     |

So the Rust parser is **~2.4x** the TS schema-free parse, **~9.7x** the Go
parser, and **~9.2x** the TS typed parse on real meet files (its scan layer
alone is ~12x the TS schema-free parse). The Go parser could not parse the 37
Vereinsmeldeliste/Vereinsergebnisliste fixtures at all. Per-file numbers:
`results/throughput-by-file.svg`.

Re-run both sides and `python3 bench/plot.py` to refresh; raw rows in
`results/comparison.csv`. `crates/meet-core/PERF.md` has the full optimization
history of the Rust parser.
