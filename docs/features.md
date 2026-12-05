# SwimMeet feature inventory

Gathered 2026-12 — basis for building out the GUI modules. Grounded in the
`meet-core` data model (`Meet`, `Session`, `Event`, `Club`, `Athlete`, `Entry`,
`Heat`, `ResultRecord`, `Split`) and in what established meet software offers
(EasyWK, Hy-Tek Meet Manager, Pro-Swim/LENEX workflows).

Design note: we want **all the features** of legacy meet software, but their UIs
are genuinely horrible — do not copy their layouts. Pool-side management in
particular wants its own surfaces, e.g. a **diff panel** showing what changed
(entries scratched, heats re-seeded, results in) rather than a spreadsheet grid.

## By module

- **Import** — file dialog + drag & drop, format auto-detect (.dsv/.lef/.lxf/.sdif),
  encoding (Windows-1252/UTF-8), strict vs lenient (`ParseOptions`), diagnostics
  panel with line:col + code (`Diagnostic`), merge of multiple club entry files,
  recent files. _(LENEX/SDIF codecs are still `todo!()` in meet-core; the GUI must
  treat a panicking parser as "not supported yet", never crash.)_
- **Meet** — meet name, course (25m/50m), sessions with dates, event program
  (number/distance/stroke/gender), add/edit/reorder events.
- **Clubs** — club table (code, name, nation, parent, billing), club detail with
  its athletes/entries/results.
- **Athletes** — searchable registry (start no, name, club, birth year, gender),
  add/edit/delete, start-number assignment, dedupe on merge.
- **Entries** — per-event entries with seed times, add/edit/scratch, seed-time
  input validation, rule checks (gender/age vs event), seed from previous results.
- **Heats & Lanes** — auto-seeding (fastest spread across heats, fastest heat
  last), lane assignment fastest-to-middle, manual override/swap, re-seed after
  scratches, start lists per heat.
- **Results** — result entry per heat/lane: final time, splits, DQ code, DNS/DNF,
  validation (splits monotonic), event ranking with ties, undo last result.
- **Reports** — entry list per club (Meldeliste), start lists, heat sheets, result
  sheets with splits, meet booklet; export to DSV8/LENEX/SDIF once meet-core grows
  write support (currently parse-only).
- **Settings** — theme (currently forced dark), language, defaults (course, lane
  count, timing precision), recent meets, autosave.

## Cross-cutting

- Workspace: one meet open, dirty flag, recent files; undo/redo; global search.
- Validation engine on top of meet-core diagnostics.

## Known model gaps (meet-core, not ours to change here)

- No relays (events are individual-only); no rounds (heats→semis→finals);
  no meet-level lane count / timing config; no points, records, officials,
  deadlines, per-entry fees; no session warm-up times; no export codecs yet.

## Build order

1. Import → 2. Meet/Athletes/Clubs (read-only tables, then editing) → 3. Entries →
   4. Heats & Lanes (pure logic on `heat_lane`, headless-testable) → 5. Results →
   6. Reports → Settings → export.

## Status (2026-12, branch feature/gui-inspect)

- **Import** — done: file picker + drag & drop, DSV8/LENEX/SDIF detection,
  strict/encoding options, panic-safe against WIP codecs, diagnostics panel.
- **Meet / Clubs / Athletes / Entries / Heats / Results / Reports / Settings** —
  done as read-only-but-interactive screens: master-detail splits, selectable
  tables, athlete search, working heat seeding (`logic::seeding`), ranking
  (`logic::ranking`), report text previews (`logic::reports`), live theme +
  lane-count settings.
- Still open: editing (add/scratch entries, enter results), export (blocked on
  meet-core write codecs), PDF/print of reports, rounds (heats→finals), relays,
  pool-side diff panel, timing integration.
