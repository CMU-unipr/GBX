import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';
import { EVIDENCE_COLUMNS, evidenceBed, evidenceTsv, mergeRegulatoryEvidence, parseRegulatoryEvidence } from '../ui/src/lib/regulation.ts';

const assembly = await readFile('testdata/example/example_genome.gbk', 'utf8');
const records = [...assembly.matchAll(/^LOCUS\s+(\S+)\s+(\d+)/gm)].map(([, name, length], index) => ({
  name, length: Number(length), index, accession: `test${index}`,
}));
const fixture = await readFile('testdata/example/regulatory_evidence_demo.tsv', 'utf8');
const items = parseRegulatoryEvidence(fixture, records);
assert.equal(items.length, 5);
assert.equal(items[0].start, 1039);
assert.equal(items[0].end, 1040);
assert.equal(items[1].qValue, 0.018);
assert.equal(items[1].factor, 'Demo factor A');
assert.equal(items[3].strand, '-');
assert.equal(items[3].record, 1);
assert.deepEqual(parseRegulatoryEvidence(evidenceTsv(items), records), items);
assert.deepEqual(parseRegulatoryEvidence(evidenceTsv([]), records), []);
assert.equal(mergeRegulatoryEvidence(items, items).length, items.length);
assert.equal(mergeRegulatoryEvidence(items, items)[0].start, 1003);
assert.deepEqual(evidenceBed(items).split('\n')[0].split('\t').slice(0, 3), [records[0].name, '1039', '1040']);
assert.equal(parseRegulatoryEvidence(fixture.replace(records[0].name, 'test0'), records)[0].contig, records[0].name);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('60709', '60708'), records), /Line 3: length mismatch/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('1040\t1040', '1040\t60710'), records), /outside the contig/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('1040\t1040', '1040\t1041'), records), /one base/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('+\tTSS', '.\tTSS'), records), /known strand/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('0.018', '1.018'), records), /q_value/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('14.2', 'Infinity'), records), /score/);
assert.throws(() => parseRegulatoryEvidence(fixture.replace('candidate', 'confirmed'), records), /status/);
assert.throws(() => parseRegulatoryEvidence(fixture, [...records, {...records[0], index: 9}]), /ambiguous contig/);
assert.throws(() => parseRegulatoryEvidence('contig\tstart', records), /TSV header/);
const legacy = fixture.split('\n').slice(1).map((row) => row.split('\t').slice(0, 10).join('\t')).join('\n');
assert.equal(parseRegulatoryEvidence(legacy, records)[1].qValue, null);
assert.equal(evidenceTsv([]).trim(), EVIDENCE_COLUMNS);
console.log('PASS: TSV provenance and optional statistics, exact contig/length, TSS strand, boundary cases, BED conversion, round-trip and deduplication.');

const source = await readFile('ui/src/lib/predict.svelte.ts', 'utf8');
const sandbox = {
  $state: (value) => value, app: { genome: {id: 1}, version: 1 },
  rna: { samples: [{id: 33, status: 'done'}], countRevision: 0, library: 'forward' },
  requests: [], notices: [],
};
sandbox.call = (command, args) => new Promise((resolve, reject) => {
  sandbox.requests.push({ command, args, resolve, reject });
});
sandbox.notify = (...args) => sandbox.notices.push(args);
const code = source.replace(/^import .*$/gm, '').replace(/^export /gm, '');
vm.createContext(sandbox);
vm.runInContext(stripTypeScriptTypes(code) + '\nObject.assign(globalThis, { pred, currentPredictions, runPredictions, runMotif, resetPredictions });', sandbox);
const { pred, app, rna, requests, currentPredictions, runPredictions, runMotif, resetPredictions } = sandbox;
const oldRun = runPredictions();
await runPredictions();
assert.equal(requests.length, 1);
rna.library = 'reverse';
const newRun = runPredictions();
requests[1].resolve({ marker: 'new' });
await newRun;
requests[0].resolve({ marker: 'old' });
await oldRun;
assert.equal(currentPredictions().marker, 'new');
rna.countRevision++;
assert.equal(currentPredictions(), null);
const failed = runPredictions();
requests.at(-1).reject(new Error('unsupported sequence'));
await failed;
assert.equal(pred.error, 'Error: unsupported sequence');
const retried = runPredictions();
requests.at(-1).resolve({ marker: 'retry' });
await retried;
assert.equal(currentPredictions().marker, 'retry');
const staleMotif = runMotif(' aag ', 0);
assert.equal(requests.at(-1).args.pattern, 'AAG');
pred.evidence = items;
app.genome = {id: 2};
resetPredictions();
requests.at(-1).resolve({ hits: [], total: 0 });
await staleMotif;
assert.equal(pred.motif, null);
assert.equal(pred.motifBusy, false);
assert.equal(pred.evidence.length, 0);
assert.equal(currentPredictions(), null);
console.log('PASS: stale prediction and motif requests, sample revision, duplicate requests, error and retry, genome reset.');
