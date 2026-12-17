/**
 * Cross-parser comparison bench (TypeScript side): parses every `*.dsv*`
 * file in a fixture directory with `@schroeer-haren/dsv` and appends CSV rows
 * with the same schema as `crates/meet-core/benches/compare_bench.rs`.
 *
 * Run from this directory (bench/):
 *
 *     npm i                                   # installs tsx (devDependency)
 *     DSV_REPO=/Users/philippbruhns/Documents/Projects/dsv \
 *       npx tsx run-ts-parse.ts --dir /path/to/fixtures --csv results/comparison.csv
 *
 * The dsv repo itself is only read, never modified; its sources are imported
 * directly (it has no runtime dependencies). Following the dsv repo's own
 * tests, files are decoded as UTF-8 (`readFileSync(path, 'utf8')`); the Rust
 * side uses its `Auto` detection (UTF-8 if valid, else Windows-1252) — see
 * bench/README.md for what this means for comparability.
 *
 * Two rows per file: `dsv-ts-schemafree` (`parseDsv`, record-level only) and
 * `dsv-ts-typed` (the typed parser matching the file's FORMAT list type).
 */

import { appendFileSync, existsSync, readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

const DSV_REPO = process.env.DSV_REPO ?? '/Users/philippbruhns/Documents/Projects/dsv';

const dsv = await import(`${DSV_REPO}/src/index.ts`);
const {
  parseDsv,
  parseWettkampfdefinitionsliste,
  parseWettkampfergebnisliste,
  parseVereinsmeldeliste,
  parseVereinsergebnisliste,
} = dsv as any;

function arg(name: string): string | undefined {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

const dir = arg('--dir') ?? process.env.COMPARE_DIR ?? 'fixtures';
const csv = arg('--csv') ?? process.env.COMPARE_CSV ?? 'comparison.csv';
const minMs = Number(arg('--min-ms') ?? process.env.COMPARE_MIN_MS ?? 200);

const HEADER = 'ts,parser,file,bytes,lines,decode_ms,best_ms,mib_s,allocs,diagnostics\n';

/** Best-of-N timing in ms: at least 3 iterations and at least `minMs` total. */
function bestOf(fn: () => unknown, minTotalMs: number): number {
  let best = Infinity;
  const start = performance.now();
  let n = 0;
  for (;;) {
    const t = performance.now();
    fn();
    best = Math.min(best, performance.now() - t);
    n++;
    if (n >= 3 && performance.now() - start >= minTotalMs) break;
  }
  return best;
}

const files = readdirSync(dir)
  .filter((f) => /\.dsv\d*z?$/i.test(f))
  .map((f) => join(dir, f))
  .filter((p) => statSync(p).isFile())
  .sort();
console.error(`${files.length} fixture files in ${dir}`);

if (!existsSync(csv)) appendFileSync(csv, HEADER);
const ts = Math.floor(Date.now() / 1000);

function listTypeOf(text: string): string {
  for (const line of text.split('\n')) {
    if (line.startsWith('FORMAT:')) {
      return line.slice('FORMAT:'.length).split(';')[0].trim();
    }
  }
  return '';
}

function typedParse(text: string, listType: string): unknown {
  switch (listType) {
    case 'Wettkampfdefinitionsliste':
      return parseWettkampfdefinitionsliste(text);
    case 'Wettkampfergebnisliste':
      return parseWettkampfergebnisliste(text);
    case 'Vereinsmeldeliste':
      return parseVereinsmeldeliste(text);
    case 'Vereinsergebnisliste':
      return parseVereinsergebnisliste(text);
    default:
      return parseDsv(text);
  }
}

for (const path of files) {
  const buf = readFileSync(path);
  const bytes = buf.length;
  const name = path.split('/').pop() ?? path;

  const t0 = performance.now();
  const text = buf.toString('utf8');
  const decodeMs = performance.now() - t0;
  const lines = text.split('\n').length - 1;
  const listType = listTypeOf(text);

  const schemafreeMs = bestOf(() => parseDsv(text), minMs);
  const schemafree = parseDsv(text);
  const typedMs = bestOf(() => typedParse(text, listType), minMs);
  const typed = typedParse(text, listType) as { diagnostics?: unknown[] };

  const mib = bytes / 1024 / 1024;
  const row = (parser: string, ms: number, diags: number) =>
    `${ts},${parser},${name},${bytes},${lines},${decodeMs.toFixed(4)},${ms.toFixed(4)},${(mib / (ms / 1000)).toFixed(2)},,${diags}\n`;
  appendFileSync(csv, row('dsv-ts-schemafree', schemafreeMs, schemafree.diagnostics?.length ?? 0));
  appendFileSync(csv, row('dsv-ts-typed', typedMs, typed.diagnostics?.length ?? 0));
  console.error(
    `${name}: ${bytes} bytes [${listType || '?'}], schemafree ${schemafreeMs.toFixed(2)} ms (${(mib / (schemafreeMs / 1000)).toFixed(0)} MiB/s), typed ${typedMs.toFixed(2)} ms (${(mib / (typedMs / 1000)).toFixed(0)} MiB/s)`,
  );
}
console.error(`wrote ${csv}`);
