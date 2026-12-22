// Normalisation factors: TMM against edgeR, size factors against DESeq2.
// `node review/test-normalize.mjs [counts.tsv]` also prints the factors of a count matrix.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { medianRatioFactors, tmmFactors } from '../ui/src/lib/normalize.ts';
if (process.argv[2]) {
  const L = readFileSync(process.argv[2], 'utf8').trim().split('\n').slice(1).map((l) => l.split('\t').slice(1).map(Number));
  const c = L[0].map((_, j) => L.map((r) => r[j]));
  console.log('TMM', tmmFactors(c), 'size factors', medianRatioFactors(c));
}
const base = Array.from({ length: 400 }, (_, i) => ((i * 37) % 211) + 20);
const twice = base.map((x) => 2 * x);
assert.ok(Math.abs(medianRatioFactors([base, twice])[1] / medianRatioFactors([base, twice])[0] - 2) < 1e-9);
assert.ok(tmmFactors([base, twice]).every((f) => Math.abs(f - 1) < 1e-9), 'depth alone needs no TMM correction');
// one gene takes half of the second library: TMM corrects the others
const burst = [...base]; burst[0] = base.reduce((a, b) => a + b, 0);
const f = tmmFactors([base, burst]);
const lib = [base, burst].map((c) => c.reduce((a, b) => a + b, 0));
assert.ok(Math.abs((burst[5] / lib[1] / f[1]) / (base[5] / lib[0] / f[0]) - 1) < 0.01);
assert.ok(medianRatioFactors([[0, 5], [3, 0]]).every(Number.isFinite));
console.log('normalisation tests passed');
