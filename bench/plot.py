#!/usr/bin/env python3
"""Visualize the cross-parser comparison CSV.

Reads bench/results/comparison.csv (schema documented in bench/README.md)
and writes:
  - results/throughput-by-file.svg  grouped bar chart, one group per fixture
                                    file (sorted by size), log-scale y axis
  - results/aggregate.svg         aggregate bars: total bytes / total best ms
                                    per parser+phase
  - results/summary.csv           aggregate numbers per parser
and prints a summary table to stdout.

Stdlib only. Usage:  python3 bench/plot.py [path/to/comparison.csv]
"""

import csv
import math
import os
import sys
from collections import defaultdict

HERE = os.path.dirname(os.path.abspath(__file__))
CSV_PATH = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "results", "comparison.csv")
OUT_DIR = os.path.join(HERE, "results")

PARSER_ORDER = ["meet-core-parse", "meet-core-scan", "dsv-go", "dsv-ts-typed", "dsv-ts-schemafree"]
PARSER_COLOR = {
    "meet-core-parse": "#2f6fdd",
    "meet-core-scan": "#7aa7ec",
    "dsv-go": "#3aa6a6",
    "dsv-ts-typed": "#e0862f",
    "dsv-ts-schemafree": "#f0c08a",
}


def load_rows():
    rows = []
    with open(CSV_PATH, newline="") as f:
        for r in csv.DictReader(f):
            diags = int(r["diagnostics"]) if r["diagnostics"] else 0
            rows.append(
                {
                    "parser": r["parser"],
                    "file": r["file"],
                    "bytes": int(r["bytes"]),
                    "lines": int(r["lines"]),
                    "decode_ms": float(r["decode_ms"]) if r["decode_ms"] else None,
                    # diagnostics == -1 marks a parse error (unsupported list type)
                    "error": diags < 0,
                    "best_ms": float(r["best_ms"]) if r["best_ms"] and diags >= 0 else None,
                    "mib_s": float(r["mib_s"]) if r["mib_s"] and diags >= 0 else None,
                    "allocs": int(r["allocs"]) if r["allocs"] else None,
                    "diagnostics": diags if diags >= 0 else 0,
                }
            )
    return rows


def svg_bar_chart(groups, path, title, log_y=True):
    """groups: list of (label, [(series, value), ...]) — one bar per series per group."""
    series = [s for _, vals in groups for s, _ in vals]
    seen = []
    for s in series:
        if s not in seen:
            seen.append(s)
    series = [s for s in PARSER_ORDER if s in seen] + [s for s in seen if s not in PARSER_ORDER]

    W = max(760, 26 * len(groups) + 150)
    H = 420
    top, bottom, left, right = 46, 64, 64, 16
    pw, ph = W - left - right, H - top - bottom

    if log_y:
        vmax = max((v for _, vals in groups for _, v in vals if v > 0), default=1)
        vmin = min((v for _, vals in groups for _, v in vals if v > 0), default=1)
        lo = math.floor(math.log10(vmin)) if vmin > 0 else 0
        hi = math.ceil(math.log10(vmax))
        y = lambda v: top + ph - (math.log10(max(v, 1e-9)) - lo) / max(hi - lo, 1) * ph
        ticks = [10.0**e for e in range(lo, hi + 1)]
    else:
        vmax = max((v for _, vals in groups for _, v in vals), default=1)
        y = lambda v: top + ph - v / vmax * ph
        ticks = [vmax * i / 4 for i in range(5)]

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" font-family="sans-serif" font-size="11">',
        f'<text x="{left}" y="24" font-size="14" font-weight="bold">{title}</text>',
    ]
    for t in ticks:
        ty = y(t)
        parts.append(f'<line x1="{left}" y1="{ty:.1f}" x2="{W - right}" y2="{ty:.1f}" stroke="#ddd"/>')
        parts.append(f'<text x="{left - 6}" y="{ty + 4:.1f}" text-anchor="end" fill="#666">{t:g}</text>')
    gw = pw / len(groups)
    bw = min(22, gw * 0.8 / len(series))
    for gi, (label, vals) in enumerate(groups):
        x0 = left + gi * gw + (gw - bw * len(series)) / 2
        for si, s in enumerate(series):
            v = dict(vals).get(s, 0)
            bh = max(1.0, top + ph - y(v)) if v > 0 else 0
            parts.append(
                f'<rect x="{x0 + si * bw:.1f}" y="{y(v) if v > 0 else top + ph:.1f}" width="{bw - 1:.1f}" height="{bh:.1f}" fill="{PARSER_COLOR.get(s, "#999")}">'
                f"<title>{label} / {s}: {v:.1f} MiB/s</title></rect>"
            )
        if len(groups) <= 40:
            parts.append(
                f'<text x="{left + gi * gw + gw / 2:.1f}" y="{H - bottom + 16}" text-anchor="middle" fill="#444" transform="rotate(-35 {left + gi * gw + gw / 2:.1f} {H - bottom + 16})">{label[:28]}</text>'
            )
    for si, s in enumerate(series):
        lx = left + 10 + si * 150
        parts.append(f'<rect x="{lx}" y="{H - 22}" width="10" height="10" fill="{PARSER_COLOR.get(s, "#999")}"/>')
        parts.append(f'<text x="{lx + 14}" y="{H - 13}" fill="#333">{s}</text>')
    parts.append("</svg>")
    with open(path, "w") as f:
        f.write("\n".join(parts))


def main():
    rows = load_rows()
    os.makedirs(OUT_DIR, exist_ok=True)

    # per-file groups (sorted by size desc, capped at 60 groups for readability)
    by_file = defaultdict(dict)
    errors = defaultdict(int)
    for r in rows:
        if r["error"]:
            errors[r["parser"]] += 1
            continue
        by_file[r["file"]][r["parser"]] = r
    files = sorted(by_file, key=lambda f: -by_file[f][list(by_file[f].keys())[0]]["bytes"])
    files = files[:60]
    groups = [
        (f, [(p, by_file[f][p]["mib_s"]) for p in PARSER_ORDER if p in by_file[f]]) for f in files
    ]
    svg_bar_chart(groups, os.path.join(OUT_DIR, "throughput-by-file.svg"),
                  "Throughput per fixture file (MiB/s, log scale) — meet-core vs @schroeer-haren/dsv")

    # aggregates (successful parses only)
    agg = defaultdict(lambda: [0, 0.0, 0, 0])  # bytes, ms, allocs, diags
    for r in rows:
        if r["error"] or r["best_ms"] is None:
            continue
        a = agg[r["parser"]]
        a[0] += r["bytes"]
        a[1] += r["best_ms"]
        a[2] += r["allocs"] or 0
        a[3] += r["diagnostics"]
    summary = []
    for p in PARSER_ORDER:
        if p not in agg:
            continue
        bytes_, ms, allocs, diags = agg[p]
        mib = bytes_ / 1_048_576
        summary.append((p, bytes_, ms, mib / (ms / 1000) if ms else 0, allocs, diags))
    svg_bar_chart(
        [(p, [(p, s)]) for p, _, _, s, _, _ in summary],
        os.path.join(OUT_DIR, "aggregate.svg"),
        "Aggregate throughput (total bytes / total best ms, MiB/s, log scale)",
    )
    with open(os.path.join(OUT_DIR, "summary.csv"), "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["parser", "total_bytes", "total_best_ms", "aggregate_mib_s", "total_allocs", "total_diagnostics"])
        for row in summary:
            w.writerow([row[0], row[1], f"{row[2]:.3f}", f"{row[3]:.2f}", row[4], row[5]])

    print(f"{'parser':22} {'MiB/s (agg)':>12} {'total MB':>10} {'best ms':>10} {'allocs':>10} {'diags':>7} {'errors':>7}")
    for p, b, ms, s, al, d in summary:
        print(f"{p:22} {s:12.1f} {b / 1_048_576:10.1f} {ms:10.1f} {al:10} {d:7} {errors.get(p, 0):7}")
    base = next((s for p, _, _, s, _, _ in summary if p == "meet-core-parse"), None)
    if base:
        for p, _, _, s, _, _ in summary:
            if p != "meet-core-parse" and s:
                print(f"speedup meet-core-parse vs {p}: {base / s:.1f}x")
    print(f"\nwrote {OUT_DIR}/throughput-by-file.svg, aggregate.svg, summary.csv")


if __name__ == "__main__":
    main()
