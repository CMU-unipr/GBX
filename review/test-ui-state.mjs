import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';
const source = await readFile('ui/src/lib/samples.svelte.ts', 'utf8');
const sandbox = {
  $state: (value) => value, app: { genome: {id: 1}, version: 1 },
  clearInterval, setInterval, notify: () => {},
  requests: [],
};
sandbox.call = (command, args) => new Promise((resolve, reject) => {
  sandbox.requests.push({ command, args, resolve, reject });
});
const code = source.replace(/^import .*$/gm, '').replace(/^export /gm, '');
vm.createContext(sandbox);
vm.runInContext(stripTypeScriptTypes(code) + '\nObject.assign(globalThis, { rna, currentDe, currentDeError, runDe, resetSamples, loadCounts, refreshSamples });', sandbox);
const { rna, app, runDe, requests, currentDe, currentDeError, resetSamples, loadCounts, refreshSamples } = sandbox;
const samples = () => [{ id: 21, name: 'A1', condition: 'A', status: 'done' }, { id: 22, name: 'B1', condition: 'B', status: 'done' }];
const setup = () => Object.assign(rna, { samples: samples(), deA: 'A', deB: 'B', deMethod: 'builtin', fdr: 0.05 });
const result = (method) => ({featureIds: [9], result: {genes: [{}], sizeFactors: [1,1], method}});
setup();
const first = runDe();
await runDe();
assert.equal(requests.length, 1, 'deduplication of same input');
rna.deMethod = 'deseq2';
rna.fdr = 0.01;
const second = runDe();
assert.equal(requests[1].args.fdr, 0.01);
assert.equal(requests[1].args.method, 'deseq2');
requests[1].resolve(result('new'));
await second;
requests[0].resolve(result('old'));
await first;
assert.equal(currentDe().method, 'new');
assert.equal(rna.deBusy, false);
rna.countRevision++;
assert.equal(currentDe(), null, 'old scan results are hidden');
const fail = runDe();
requests.at(-1).reject(new Error('R failed'));
await fail;
assert.equal(currentDeError(), 'Error: R failed');
const before = requests.length;
await runDe();
assert.equal(requests.length, before, 'failed input requires explicit retry');
const retry = runDe(true);
requests.at(-1).resolve(result('recovered'));
await retry;
assert.equal(currentDe().method, 'recovered');
rna.samples.push({ id: 23, condition: 'B', status: 'running' });
assert.equal(currentDe(), null);
await runDe();
assert.equal(requests.length, before + 1, 'running replicate blocks DE');
rna.samples.at(-1).status = 'failed';
await runDe();
assert.equal(requests.length, before + 1, 'failed replicate blocks DE');
setup();
rna.fdr = 0.1;
const changingGenome = runDe();
resetSamples();
app.genome = {id: 2};
requests.at(-1).resolve(result('stale'));
await changingGenome;
assert.equal(rna.de, null);
assert.equal(rna.deBusy, false);
setup();
const oldCounts = loadCounts();
rna.library = 'reverse';
const newCounts = loadCounts();
requests.at(-1).resolve({features: [{id: 12}]});
await newCounts;
requests.at(-2).resolve({features: [{id: 11}]});
await oldCounts;
assert.equal(rna.counts.features[0].id, 12);
const oldList = refreshSamples();
app.genome = {id: 3};
requests.at(-1).resolve([]);
await oldList;
assert.equal(rna.samples.length, 2);
console.log('PASS: request deduplication, method and FDR changes, late DE response, rescan, retry, running/failed replicate, genome switch, stale count and sample-list responses.');

const appSource = await readFile('ui/src/App.svelte', 'utf8');
const exampleSource = appSource.slice(appSource.indexOf('  async function tryExample()'), appSource.indexOf('  async function openProjectText'));
const example = {
  app: {busy: false, genome: null, railOpen: false, tableOpen: false},
  openingExample: false, exampleNotice: '', window: {innerHeight: 700},
  railTab: 'contigs', bottomTab: 'features', tableH: 250,
  rna: {samples: []}, opens: [], bamImports: [], allPresent: true, rejectOpen: false,
};
example.canReplaceGenome = () => true;
example.exampleDir = async () => 'C:\\example';
example.call = async (command) => command === 'file_exists' ? example.allPresent : null;
example.openPath = async (path) => {
  example.opens.push(path);
  if (example.rejectOpen) throw new Error('test open error');
  return {id: 42};
};
example.loaded = (genome) => { example.app.genome = genome; };
example.addBams = async (paths) => {
  example.bamImports.push(paths);
  example.rna.samples = paths.map(() => ({status: 'done'}));
};
vm.createContext(example);
vm.runInContext(stripTypeScriptTypes(exampleSource) + '\nglobalThis.tryExample = tryExample;', example);
await Promise.all([example.tryExample(), example.tryExample()]);
assert.equal(example.opens.length, 1, 'double-click opens a single example');
assert.equal(example.opens[0], 'C:\\example\\example_genome.gbk');
assert.equal(example.bamImports[0].length, 6);
assert.equal(example.bottomTab, 'features', 'the example opens on the gene list');
assert.equal(example.app.busy, false);
example.allPresent = false;
await example.tryExample();
assert.equal(example.bamImports.length, 1);
assert.match(example.exampleNotice, /six demo BAM/);
example.rejectOpen = true;
await example.tryExample();
assert.match(example.exampleNotice, /test open error/);
assert.equal(example.app.busy, false);
console.log('PASS: example double click, Windows paths, six-sample QC, missing files and failure recovery.');
