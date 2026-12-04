import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';
import { readBookmarks, locusCoordinates } from '../ui/src/lib/bookmarks.ts';
import { sampleSheetJson, parseSampleSheet } from '../ui/src/lib/sample-sheet.ts';
import { searchCommands, recentCommand } from '../ui/src/lib/commands.ts';

const record = { index: 0, name: 'ctg-1', accession: 'ACC', length: 864 };
const other = { index: 1, name: 'ctg-2', accession: 'DEF', length: 301 };
assert.equal(locusCoordinates(record, -0.5, 120.5), 'ctg-1:1-121');
assert.equal(locusCoordinates(record, 100, 60), null);

async function loadVm(file, exports, context) {
  const source = await readFile(file, 'utf8');
  const code = source.replace(/^import .*$/gm, '').replace(/^export /gm, '');
  vm.createContext(context);
  vm.runInContext(stripTypeScriptTypes(code) + `\nObject.assign(globalThis, { ${exports} });`, context);
  return context;
}

const notebook = await loadVm('ui/src/lib/notebook.ts', 'notebookJson, importNotebook', { readBookmarks });
const note = { id: 'one', locus: { label: 'Peak', record: 'ctg-1', recordLength: 864, start: 5, end: 15 },
  text: 'first\nsecond', tags: ['peak'], status: 'candidate',
  createdAt: '2026-12-04T20:00:00Z', updatedAt: '2026-12-04T20:00:00Z' };
const bundle = notebook.notebookJson([note], [record, other]);
const result = notebook.importNotebook(bundle, [other, record], []);
assert.equal(result.added.length, 1);
assert.equal(result.added[0].text, note.text);
assert.equal(notebook.importNotebook(bundle, [record, other], [note]).duplicates, 1);
assert.equal(notebook.importNotebook(bundle, [record, other], [{...note, text: 'edited'}]).conflicts, 1);
assert.throws(() => notebook.importNotebook(bundle, [record, {...other, length: 300}], []), /reference names/);
const invalid = notebook.notebookJson([{...note, locus: {...note.locus, end: 865}}], [record, other]);
assert.equal(notebook.importNotebook(invalid, [record, other], []).invalid, 1);
console.log('PASS: notebook sharing preserves multiline notes, checks the assembly and keeps local conflicts.');

const samples = [
  { id: 1, path: 'C:\\runs\\one.bam', name: 'old', condition: 'before' },
  { id: 2, path: '/runs/two.bam', name: 'second', condition: 'after' },
];
const sheet = sampleSheetJson(samples);
assert.equal(sheet.includes('runs'), false);
assert.deepEqual(parseSampleSheet(sheet, samples).map((value) => value.id), [1, 2]);
assert.throws(() => parseSampleSheet(sheet, [...samples, {...samples[0], id: 3}]), /Ambiguous/);
assert.throws(() => parseSampleSheet(sheet, samples.slice(1)), /not loaded/);
const renamed = JSON.parse(sheet);
renamed.samples[0].name = ' replicate 1 ';
renamed.samples[0].condition = ' heat ';
assert.equal(parseSampleSheet(JSON.stringify(renamed), samples)[0].condition, 'heat');
assert.equal(parseSampleSheet(JSON.stringify(renamed), samples)[0].name, 'replicate 1');
assert.equal(samples[0].condition, 'before');
renamed.samples.push(renamed.samples[0]);
assert.throws(() => parseSampleSheet(JSON.stringify(renamed), samples), /repeated/);
console.log('PASS: sample sheet round trip, exact BAM matches, trimming and atomic validation.');

const commands = [
  { id: 'details', label: 'Feature table', desc: 'Compare annotations' },
  { id: 'compare', label: 'Compare loci', desc: 'Two loci', aliases: ['confronta loci'] },
  { id: 'qc', label: 'Sample QC', desc: 'PCA', aliases: ['qualità'] },
];
assert.equal(searchCommands(commands, 'qualita')[0].id, 'qc');
assert.equal(searchCommands(commands, 'Compare')[0].id, 'compare');
assert.equal(searchCommands(commands, 'confronta loci')[0].id, 'compare');
assert.deepEqual(searchCommands(commands, '', ['qc', 'retired', 'qc']).map((item) => item.id), ['qc', 'details', 'compare']);
assert.deepEqual(recentCommand(['details', 'qc', 'compare'], 'qc'), ['qc', 'details', 'compare']);
console.log('PASS: palette accents, aliases, relevance order and recent-action history.');

const requests = [], notifications = [];
const store = await loadVm('ui/src/lib/store.svelte.ts', 'app, selectFeature, goto, setGenome', {
  $state: (value) => value, localStorage: {}, setTimeout, clearTimeout,
  call: (command, args) => new Promise((resolve, reject) => requests.push({ command, args, resolve, reject })),
  notify: (message) => notifications.push(message),
});
store.setGenome({ id: 1, records: [record, other], warnings: [] });
const a = store.selectFeature(1);
const b = store.selectFeature(2);
requests[1].resolve({ feature: { id: 2 } });
await b;
requests[0].resolve({ feature: { id: 1 } });
await a;
assert.equal(store.app.detail.feature.id, 2);
const go = store.goto('ctg-2:1-40');
store.setGenome({ id: 2, records: [record, other], warnings: [] });
requests[2].resolve({ type: 'region', record: 1, start: 0, end: 40 });
assert.equal(await go, false);
assert.equal(store.app.record, 0);
console.log('PASS: stale detail and coordinate requests cannot overwrite the current workspace.');
