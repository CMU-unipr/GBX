import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';
import { readBookmarks } from '../ui/src/lib/bookmarks.ts';

const noteModule = await readFile('ui/src/lib/notebook.ts', 'utf8');
const noteContext = vm.createContext({ readBookmarks });
vm.runInContext(stripTypeScriptTypes(noteModule.replace(/^import .*$/gm, '').replace(/^export /gm, '')) +
  '\nObject.assign(globalThis, { findNotes, readNotes, notebookTsv, noteTags });', noteContext);
const { findNotes, readNotes, notebookTsv, noteTags } = noteContext;

const record = { index: 0, name: 'ctg-1', accession: 'ACC', length: 864, circular: true };
const locus = { label: 'Promoter window', record: 'ctg-1', recordLength: 864, start: 5, end: 15 };
const note = { id: 'one', locus, text: 'Possible peak\nReview replicates', tags: ['peak'],
  status: 'candidate', createdAt: '2026-12-04T20:00:00Z', updatedAt: '2026-12-04T20:00:00Z' };
const plain = (value) => JSON.parse(JSON.stringify(value));
assert.deepEqual(plain(noteTags('RNA, coverage, RNA, , Peak')), ['rna','coverage','peak']);
assert.deepEqual(plain(readNotes([note, note, {...note,id: 'bad', status: 'fixed'}], [record])), [note]);
assert.equal(readNotes([note], [{...record, length: 150}]).length, 0);
assert.deepEqual(plain(findNotes([note], 'promoter replicates', 'candidate')), [note]);
assert.deepEqual(plain(findNotes([note], 'promoter', 'reviewed')), []);
assert.match(notebookTsv([note]), /\t6\t15\tcandidate\tpeak\tPossible peak Review replicates\t/);
assert.match(notebookTsv([{...note, text: '=1+2'}]), /\t'=1\+2\t/);
console.log('PASS: notebook coordinate validation, deduplication, tags, search and safe TSV formatting.');

async function loadVm(file, exports, context) {
  const source = await readFile(file, 'utf8');
  const code = source.replace(/^import .*$/gm, '').replace(/^export /gm, '');
  vm.createContext(context);
  const externalClass = exports.includes('ViewData') ? 'ViewData' : '';
  vm.runInContext(stripTypeScriptTypes(code, { mode: externalClass ? 'transform' : 'strip' }) + `\nObject.assign(globalThis, { ${exports} });`, context);
  return context;
}

const session = await loadVm('ui/src/lib/session-report.ts', 'buildSessionReport', {
  app: { genome: { name: 'x', path: 'C:\\private\\unit.gbk', format: 'genbank', records: [record] }, start: 5.2, end: 15.1, edits: 2, notes: [note], bookmarks: [locus] },
  rna: { library: 'auto', minMapq: 10, countMultimapping: false, normalize: true, unit: 'tpm',
    deA: 'control', deB: 'treated', deMethod: 'deseq2', fdr: 0.05, samples: [
      { path: '/private/sample.bam', name: 'a', condition: 'control', status: 'done', matchedRecords: 1, unmatchedReferences: [], result: {} }
    ] },
  pred: {evidence: [{}]}, tracks: {list: [{id: 1, name: 'x.vcf'}], filePaths: {1:'/private/x.vcf'}, hidden: [1]},
  libraryOf: () => 'reverse', currentDe: () => null, currentRecord: () => record,
});
const manifest = session.buildSessionReport();
const json = JSON.stringify(manifest);
assert.equal(manifest.assembly.filename, 'unit.gbk');
assert.equal(manifest.assembly.unsavedAnnotationEdits, 2);
assert.equal(manifest.view.start, 6);
assert.equal(manifest.view.end, 16);
assert.equal(manifest.samples[0].resolvedLibrary, 'reverse');
assert.equal(manifest.differentialExpression.currentResult, null);
assert.equal(manifest.tracks[0].visible, false);
assert.ok(!json.includes('private'));
assert.ok(!json.includes(note.text));
console.log('PASS: provenance captures the current context without full paths or note contents.');

const requests = [];
const call = (command, args) => new Promise((resolve, reject) => requests.push({ command, args, resolve, reject }));
const contexts = await loadVm('ui/src/lib/tracks.svelte.ts', 'tracks, addTrackPaths, loadTrackRegions, resetTracks', {
  app: {genome: {id: 1}, record: 0, version: 1, start: 0, end: 100},
  call, notify() {}, $state: (value) => value,
});
const importOld = contexts.addTrackPaths(['/test/old.vcf']);
contexts.app.genome = {id: 2};
contexts.resetTracks();
requests.shift().resolve({id: 9, name:'old.vcf', unmatched:[], count:1, kind:'variants'});
await importOld;
assert.equal(contexts.tracks.list.length, 0);
const importing = contexts.addTrackPaths(['/test/current.vcf']);
requests.shift().resolve({id: 10, name:'current.vcf', unmatched:[], count:1, kind:'variants'});
await importing;
assert.equal(contexts.tracks.filePaths[10], '/test/current.vcf');
const oldRegion = contexts.loadTrackRegions(350);
contexts.app.record = 1;
const newRegion = contexts.loadTrackRegions(350);
const first = requests.shift(), second = requests.shift();
second.resolve({kind: 'variants', items: [{label: 'new'}]});
await newRegion;
first.resolve({kind: 'variants', items: [{label: 'old'}]});
await oldRegion;
assert.equal(contexts.tracks.region[10].data.items[0].label, 'new');
console.log('PASS: delayed track import and region data cannot overwrite the current assembly or contig.');

const view = await loadVm('ui/src/lib/viewdata.ts', 'ViewData', {call, setTimeout, clearTimeout});
const v = new view.ViewData(() => {});
v.ensure(1, 0, 0, 1000, 0, 100, false, 11, 350, false);
v.reset();
v.ensure(1, 0, 0, 1000, 0, 100, false, 11, 350, false);
const old = requests.shift(), fresh = requests.shift();
old.resolve({features: [{id: 1}], truncated: true});
fresh.resolve({features: [{id: 2}], truncated: false});
await Promise.resolve();
assert.equal(v.features[0].id, 2);
assert.equal(v.truncated, false);
console.log('PASS: reset invalidates in-flight annotation responses even with the same window.');
