// Cross-parser comparison bench (Go side): parses every *.dsv* file in a
// fixture directory with github.com/konrad2002/dsvparser and appends CSV rows
// with the same schema as the Rust and TypeScript runners (see bench/README.md).
//
// Run from bench/go-runner/:
//
//	go run . --dir /path/to/fixtures --csv ../results/comparison.csv
//
// The dsvparser repo is only read (via the `replace` directive in go.mod),
// never modified. Note: dsvparser only implements Wettkampfdefinitionsliste and
// Wettkampfergebnisliste — files of other list types fail with "nicht
// implementiert" and are recorded with diagnostics = -1 (excluded from charts).
package main

import (
	"bytes"
	"flag"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"time"

	"github.com/konrad2002/dsvparser/parser"
)

const header = "ts,parser,file,bytes,lines,decode_ms,best_ms,mib_s,allocs,diagnostics\n"

func main() {
	dir := flag.String("dir", os.Getenv("COMPARE_DIR"), "fixture directory")
	csvPath := flag.String("csv", os.Getenv("COMPARE_CSV"), "output CSV (appended)")
	minMs := flag.Int("min-ms", 200, "minimum total measured time per file")
	flag.Parse()
	if *dir == "" {
		*dir = "fixtures"
	}
	if *csvPath == "" {
		*csvPath = "comparison.csv"
	}

	entries, err := os.ReadDir(*dir)
	if err != nil {
		panic(err)
	}
	var files []string
	for _, e := range entries {
		if !e.IsDir() && isDsvFile(e.Name()) {
			files = append(files, filepath.Join(*dir, e.Name()))
		}
	}
	sort.Strings(files)
	fmt.Fprintf(os.Stderr, "%d fixture files in %s\n", len(files), *dir)

	needHeader := true
	if st, err := os.Stat(*csvPath); err == nil && st.Size() > 0 {
		needHeader = false
	}
	out, err := os.OpenFile(*csvPath, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o644)
	if err != nil {
		panic(err)
	}
	defer out.Close()
	if needHeader {
		out.WriteString(header)
	}
	ts := time.Now().Unix()

	for _, path := range files {
		dat, err := os.ReadFile(path)
		if err != nil {
			panic(err)
		}
		name := filepath.Base(path)
		lines := bytes.Count(dat, []byte{'\n'}) + 1

		parse := func() (interface{}, error) {
			return parser.NewReader(bytes.NewReader(dat)).Read()
		}

		// best-of-N timing
		best := time.Duration(1 << 62)
		start := time.Now()
		n := 0
		var firstErr error
		for {
			t0 := time.Now()
			_, err := parse()
			d := time.Since(t0)
			if d < best {
				best = d
			}
			if n == 0 {
				firstErr = err
			}
			n++
			if n >= 3 && time.Since(start) >= time.Duration(*minMs)*time.Millisecond {
				break
			}
		}

		// allocation count for one parse (mallocs delta)
		var m1, m2 runtime.MemStats
		runtime.GC()
		runtime.ReadMemStats(&m1)
		parse()
		runtime.ReadMemStats(&m2)
		mallocs := m2.Mallocs - m1.Mallocs

		mib := float64(len(dat)) / 1048576.0
		diags := 0
		bestMs := best.Seconds() * 1000
		mibS := mib / (best.Seconds())
		if firstErr != nil {
			diags = -1 // parse failed (unsupported list type) — excluded from charts
			fmt.Fprintf(os.Stderr, "%s: %d bytes, ERROR: %v\n", name, len(dat), firstErr)
		} else {
			fmt.Fprintf(os.Stderr, "%s: %d bytes, best %.2f ms (%.0f MiB/s), %d mallocs\n",
				name, len(dat), bestMs, mibS, mallocs)
		}
		// Go reads raw bytes; the scanner decodes UTF-8 runes inline -> no separate decode_ms
		fmt.Fprintf(out, "%d,dsv-go,%s,%d,%d,,%.4f,%.2f,%d,%d\n",
			ts, name, len(dat), lines, bestMs, mibS, mallocs, diags)
	}
	fmt.Fprintf(os.Stderr, "wrote %s\n", *csvPath)
}

func isDsvFile(name string) bool {
	l := strings.ToLower(name)
	return strings.HasSuffix(l, ".dsv") || strings.HasSuffix(l, ".dsv6") ||
		strings.HasSuffix(l, ".dsv7") || strings.HasSuffix(l, ".dsv8") ||
		strings.HasSuffix(l, ".dsv8z")
}
