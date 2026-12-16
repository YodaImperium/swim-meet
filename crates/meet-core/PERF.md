# DSV8 parser — performance & decision log

Purpose: single place that records **what was changed, why, and what it
measured**, so we can write an article about the zero-copy parser at the end.
Append every experiment and every landed change here.

## How to reproduce the numbers

```bash
cargo bench -p meet-core --bench parse_bench          # 8 MiB synthetic inputs
SWIM_BENCH_MB=64 cargo bench -p meet-core             # bigger synthetic inputs
# real files: drop *.dsv/*.dsv7/*.dsv8 into crates/meet-core/fixtures/
cargo test -p meet-core                              # correctness (20 tests)
```

The bench reports `decode_only` / `scan_only` / `parse` in MiB/s (criterion
`Throughput::Bytes`) and prints **allocations per parse** (counting global
allocator in `benches/parse_bench.rs`) plus entity counts.

Machine note: this dev machine is noisy (±20% run-to-run on wall-clock
criterion numbers). For A/B decisions use **min-of-N inside one process**
(see "in-process A/B" below), not single criterion runs.

Synthetic 8 MiB inputs (`benches/parse_bench.rs`):
`dsv8_meldeliste_synth` ≈ 33k athletes (PNMELDUNG) + ~215k entries (STARTPN)
+ relays; `dsv8_ergebnisliste_synth` ≈ 33k persons × ~3.5 PNERGEBNIS each
+ splits + reactions.

## Baseline (before any optimization, first working parser)

- parse meldeliste ~85 MiB/s, ergebnisliste ~93 MiB/s (criterion, noisy)
- every text field allocated an owned `String`

## Decision log

| # | Change | Why (decision) | Measured impact |
|---|--------|----------------|-----------------|
| 1 | All model text fields are `Cow<'a, str>`, filled with `Cow::Borrowed` slices of the (UTF-8-validated) input. Chose `Cow` over plain `&'a str` because the GUI stores `Meet` in app state (`Meet<'static>`), which a self-referential struct cannot express. Commit `2181531` "remove string copy allocations" | zero-copy: no per-field allocation/copy; input must be valid UTF-8 (BOM stripped), legacy CP1252 decoded caller-side via `decode_input(.., SourceEncoding::Auto)` | removed ~all per-field `String` allocs; parse of 6.4 KB real fixture: 90 allocs total |
| 2 | Input contract: parser takes `&[u8]`, validates UTF-8 once (`str::from_utf8`), clean `Err(DSV8_NOT_UTF8)` otherwise. `encoding` removed from `ParseOptions`; decoding is caller-side | one validation pass (~11–30 GiB/s) instead of per-field lossy conversion | decode_only bench: 11–30 GiB/s |
| 3 | FxHash (`FxHasher`, `common.rs`) for all parser lookup maps | integer/tuple keys; faster than SipHash for small keys | part of dispatch/lookup speedup |
| 4 | Single-pass dispatch: fn-pointer `Handler` match on the record keyword + per-list-type `ALLOWED` bitmask (u64) | one match per line instead of nested if/else chains | — |
| 5 | Lazy line-start table in `DiagnosticCollector` (computed only when a diagnostic is emitted) | diagnostics are the cold path; no per-line work | — |
| 6 | Scanning iterators: `Lines` (memchr `\n`), `Record::split()` + `Fields` as a **manual byte loop** per line. A/B tested three variants in-process (min-of-10, 8 MiB): old 3-pass memchr 7.73 ms, memchr2-fused (`:`+`\n` one pass) 9.43 ms (**regression, rejected** — `:` occurs inside time values, many false candidates), manual loop **7.26 ms** | lines are short; a tight byte loop beats per-separator memchr calls; memchr2 fusion loses | scan layer 7.26 ms/8 MiB ≈ 1102 MiB/s in-process; criterion scan_only ~650–700 MiB/s |
| 7 | Field offsets are line-relative; handlers take `(line, Fields, base = line offset)` | avoids absolute-offset arithmetic in the hot loop | — |
| 8 | `:` after the first is data (times `00:01:44,89` contain colons) | correctness of field splitting | — |

After nr 6 the scan layer was ~17% of parse time; the handler/model layer
(dispatch + field parsing + map probes + arena pushes) is ~83% — measured:
scan_only ≈ 12 ms vs parse ≈ 71 ms per 8 MiB.

## Open levers (ranked, after the arena pass)

1. **Per-record dispatch + field handling** (~50 ms of the ~55 ms handler
   layer per 8 MiB meldeliste): record-keyword match chain, per-field
   trim/parse/UTF-8 checks, span computation. Ideas: first-byte switch on the
   record keyword, trim once in the `Fields` iterator instead of in every
   helper (probe says double-trim is negligible, so only if profiling shows it).
2. Deferred reference resolution — **rejected by measurement**: sorted Vec +
   binary search lost to FxHashMap (13.1 vs 2.9 ms at 208k entries). Keep the
   maps, pre-sized (done, nr 7).
3. Per-result `splits` / relay `members` Vecs (remaining ~35k allocs per 8 MiB
   ergebnisliste) — inline small storage or a shared split arena.
4. Diagnostics path: `format!` runs even when the diagnostic cap drops the
   entry — gate message construction on the cap.

## In-process A/B harness

Used for reliable comparisons on the noisy machine: a scratch binary that
runs each variant min-of-10 in one process on the 8 MiB synthetic input.

## Measurements

| Date | Change | scan_only | parse meldeliste | parse ergebnisliste | parse real fixture | allocs per parse |
|------|--------|-----------|------------------|---------------------|--------------------|-----------------|
| (pre-opt) | — | — | ~85 MiB/s | ~93 MiB/s | — | many (String per field) |
| 2026-12-16 | manual-loop iterators (nr 6) | ~642 MiB/s | ~102 MiB/s (78.7 ms/8 MiB) | ~103 MiB/s (77.5 ms/8 MiB) | ~98 MiB/s | 40,149 (48.4 MB) meldeliste / 201,940 (46.6 MB) ergebnisliste / 90 real |
| 2026-12-16 | arena pass (nr 7–9 below) | ~747 MiB/s | **~153 MiB/s (54.7 ms/8 MiB, −30% vs baseline)** | **~123 MiB/s (68.3 ms)** | **~187 MiB/s** | **4,786 (94.5 MB) / 148,683 (72.1 MB) / 42 (81 KB)** |
| | | | | | | |

## Probe findings (2026-12-16, min-of-10 in one process, /tmp probes)

Question: is arena construction (Vec growth + HashMap tables + small per-entity
Vecs) the main parse overhead? Scale: 8 MiB meldeliste ≈ 250k lines, 35k
athletes, 208k entries.

| Component | Time | Allocs | Verdict |
|---|---|---|---|
| FxMap get/insert 208k, default (current) | 4.39 ms | 17 | rehash cost is real but small in count |
| FxMap get/insert 208k, `with_capacity` | 2.85 ms | 1 | **pre-sizing wins ~1.5 ms per big map** |
| sorted Vec + binary search, 208k lookups | 13.13 ms | — | **loses to hashing** — deferred sort-based resolution is NOT the way at this scale |
| Vec push 208k entries, growth vs reserve | 0.52 vs 0.29 ms | 17 vs 1 | small win from reserve |
| 33k `nationalities` Vecs (1 alloc each) | 1.86 ms | 33,015 | **the bulk of the 40k allocs** — inline them |
| `swim_time_to_millis` × 215k fields | 3.36 ms | 0 | field parsing total ≈ 7.5 ms/8 MiB |
| `parse_u32` × 430k fields | 3.71 ms | 0 | double-trim is negligible (3.71 vs 3.59 ms) |

Conclusion: arena construction ≈ 8–10 ms of the ~66 ms handler layer
(~12–15%), field parsing ≈ 8 ms. **Arena construction is not the dominant
cost, but it is the cheapest to fix**: pre-size + inline nationalities kills
~40k allocs / 48 MB of traffic and ~3–4 ms. The dominant remaining cost is
per-record dispatch + field handling (~50 ms) — next lever.

## Changes after the probes

| # | Change | Why | Measured impact |
|---|--------|-----|-----------------|
| 7 | Pre-sizing pre-pass: one `memchr_iter('\n')` count (~0.5 ms/8 MiB), then arenas `Vec::with_capacity` + maps `with_capacity_and_hasher`. `entries`/`entry_by_key` get the full line count (exact upper bound); events/results/pendings/entities get line count/4 (bounded memory, still no rehash at realistic ratios) | kill all rehash/realloc work during the parse pass | meldeliste parse 78.7 → 54.7 ms/8 MiB; allocs 40,149 → 4,786 |
| 8 | `Athlete.nationalities: Vec<[u8;3]>` → `[Option<[u8;3]>; 3]` (inline) | killed 1 heap alloc per athlete (33k per 8 MiB — most of the remaining alloc count) | part of the 40k → 4.8k drop |
| 9 | `entry_for` returns `(EntryId, existed)`; `handle_startpn` reuses the flag instead of a second `entry_by_key.get` | one map probe per entry instead of two | part of the parse speedup |

Notes for the article:
- Alloc **bytes** went up (48 → 94 MB per 8 MiB) because capacities are reserved
  up front; pages are mmap-backed and only touched on write, and the win is in
  eliminated rehash/malloc traffic (count 40k → 4.8k) and wall time (−30%).
- Remaining allocs: per-result `splits` Vecs in ergebnislisten (~35k/8 MiB),
  relay `members` Vecs, and `format!` in the diagnostics path (runs even when
  the diagnostic cap drops the entry — could gate on the cap; known issue).
- The dominant remaining cost is per-record dispatch + field handling
  (~50 ms of ~55 ms handler layer per 8 MiB): record-keyword match, per-field
  trim/parse/UTF-8 checks, span computation. Next lever.
