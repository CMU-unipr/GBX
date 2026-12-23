import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { stripTypeScriptTypes } from 'node:module';
import vm from 'node:vm';
import { makeBookmark, bookmarkRecord, readBookmarks } from '../ui/src/lib/bookmarks.ts';
import { evidenceTsv, parseRegulatoryEvidence } from '../ui/src/lib/regulation.ts';
import { presetConfig, TRACK_PRESETS } from '../ui/src/lib/track-presets.ts';

const noteModule = await readFile('ui/src/lib/notebook.ts', 'utf8');
const noteContext = vm.createContext({ readBookmarks });
vm.runInContext(stripTypeScriptTypes(noteModule.replace(/^import .*$/gm, '').replace(/^export /gm, '')) +
  '\nObject.assign(globalThis, { readNotes });', noteContext);
const { readNotes } = noteContext;

const record = { index: 0, name: 'ctg-1', length: 864 };
const other = { index: 1, name: 'ctg-2', length: 301 };
const bookmark = makeBookmark('  candidate peak  ', record, -0.5, 76.1);
assert.deepEqual(bookmark, { label: 'candidate peak', record: 'ctg-1', recordLength: 864, start: 0, end: 77 });
assert.equal(makeBookmark('blank', record, 20, Number.NaN), null);
assert.equal(makeBookmark('blank', record, 90, 50), null);
assert.equal(makeBookmark('   ', record, 20, 40), null);
assert.equal(bookmarkRecord(bookmark, [other, { ...record, index: 1 }]), 1);
assert.equal(bookmarkRecord(bookmark, [{ ...record, length: 865 }]), -1);
assert.equal(bookmarkRecord(bookmark, [record, { ...record, index: 1 }]), -1);
assert.deepEqual(readBookmarks(undefined, [record]), []);
assert.deepEqual(readBookmarks([null, 'bad', { ...bookmark, start: '1' }, { ...bookmark, end: 865 }, bookmark], [record]), [bookmark]);
assert.deepEqual(readBookmarks(JSON.parse(JSON.stringify([bookmark])), [record, other]), [bookmark]);

assert.equal(TRACK_PRESETS.length, 4);
assert.equal(presetConfig('coverage').groupTracks, true);
assert.equal(presetConfig('coverage').showSeqPane, false);
assert.equal(presetConfig('sequence').showFrames, true);
assert.equal(presetConfig('sequence').showSeqPane, true);
assert.equal(presetConfig('regulation').showPredictions, true);
assert.equal(presetConfig('browse').showGc, true);

const source = await readFile('ui/src/lib/project.ts', 'utf8');
const importedEvidence = parseRegulatoryEvidence(
  'contig\tcontig_length\tstart\tend\tstrand\tkind\tstatus\tlabel\tmethod\tsource\n' +
  'ctg-1\t864\t8\t8\t+\tTSS\tcandidate\tExample\tFixture\tTest\n', [record]);
const exampleNote = {
  id: 'n1', locus: bookmark, text: 'Peak overlaps the candidate region', tags: ['peak'],
  status: 'candidate', createdAt: '2026-12-04T20:00:00Z', updatedAt: '2026-12-04T20:05:00Z',
};
const sandbox = {
  tracks: { list: [{id: 20}, {id: 99}], filePaths: {20: '/test/variants.vcf'}, hidden: [20] },
  readNotes,
  isTrackFile: (path) => path.endsWith('.vcf'),
  async addTrackPaths(paths) {
    sandbox.tracks.list = [{id: 65}];
    sandbox.tracks.filePaths[65] = paths[0];
    return sandbox.tracks.list;
  },
  pred: { evidence: importedEvidence },
  evidenceTsv,
  parseRegulatoryEvidence,
  app: { genome: { id: 1, path: '/test/assembly.gbk', records: [record] }, bookmarks: [bookmark], notes: [exampleNote],
    settings: {appearance: 'manga', theme: 'light', showFrames: true}, start: 0, end: 200 },
  rna: {samples: [], library: 'auto', groupTracks: false, deMethod: 'deseq2'},
  isDesktop: true,
  readBookmarks,
  saveSettings() {},
  showRecord() {},
  notify() {},
  async call(command) {
    if (command === 'file_exists') return true;
    if (command === 'open_path') return { id: 2, name: 'assembly', records: [record] };
    throw new Error(command);
  },
};
sandbox.currentRecord = () => sandbox.app.genome.records[0];
sandbox.installGenome = (genome) => {
  sandbox.app.genome = genome; sandbox.app.bookmarks = []; sandbox.app.notes = []; sandbox.pred.evidence = [];
  sandbox.tracks.list = []; sandbox.tracks.hidden = []; sandbox.tracks.filePaths = {};
};
vm.createContext(sandbox);
vm.runInContext(stripTypeScriptTypes(source.replace(/^import .*$/gm, '').replace(/^export /gm, '')) +
  '\nObject.assign(globalThis, { buildProject, loadProject });', sandbox);
const saved = sandbox.buildProject();
assert.deepEqual(JSON.parse(JSON.stringify(saved.bookmarks)), [bookmark]);
assert.deepEqual(JSON.parse(JSON.stringify(saved.fileTracks)), [{ path: '/test/variants.vcf', hidden: true }]);
assert.deepEqual(JSON.parse(JSON.stringify(saved.notes)), [exampleNote]);
await sandbox.loadProject(JSON.stringify({...saved, settings: { appearance: 'classic', theme: 'dark', showFrames: false }}),
  '/test/sample.gbx', sandbox.installGenome);
assert.equal(sandbox.app.genome.id, 2);
assert.equal(sandbox.app.settings.appearance, 'manga');
assert.equal(sandbox.app.settings.theme, 'light'); // light or dark is a choice of this computer, not of the project
assert.equal(sandbox.app.settings.showFrames, false);
assert.equal(sandbox.app.bookmarks[0].label, bookmark.label);
assert.deepEqual(sandbox.pred.evidence, importedEvidence);
assert.equal(sandbox.app.notes[0].id, 'n1');
assert.equal(sandbox.rna.deMethod, 'deseq2');
assert.equal(sandbox.tracks.hidden[0], 65);
assert.equal(sandbox.tracks.filePaths[65], '/test/variants.vcf');
delete saved.bookmarks;
delete saved.regulatoryEvidenceTsv;
delete saved.notes;
delete saved.fileTracks;
delete saved.rna.deMethod;
await sandbox.loadProject(JSON.stringify(saved), '/test/legacy.gbx', sandbox.installGenome);
assert.equal(sandbox.app.bookmarks.length, 0);
assert.equal(sandbox.app.notes.length, 0);
assert.equal(sandbox.tracks.list.length, 0);
assert.equal(sandbox.rna.deMethod, 'builtin');
assert.deepEqual(sandbox.pred.evidence, []);
console.log('PASS: bookmark bounds and assembly matching, four presets, .gbx bookmark and regulatory evidence round-trip, legacy project compatibility and local appearance.');

const css = await readFile('ui/src/app.css', 'utf8');
const colors = (block) => Object.fromEntries([...block.matchAll(/--([\w-]+):\s*(#[\da-f]{6});/g)].map(([, key, value]) => [key, value]));
const brightness = (hex) => {
  const values = hex.slice(1).match(/../g).map((part) => parseInt(part, 16) / 255)
    .map((v) => v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
  return values[0] * 0.2126 + values[1] * 0.7152 + values[2] * 0.0722;
};
const contrast = (one, two) => {
  const pair = [brightness(one), brightness(two)].sort((a, b) => b - a);
  return (pair[0] + 0.05) / (pair[1] + 0.05);
};
for (const block of css.matchAll(/:root\[data-appearance='manga'\](?:\[data-theme='dark'\])? \{([^}]+)\}/g)) {
  const c = colors(block[1]);
  for (const [front, back] of [['ink','surface'], ['ink-muted','panel'], ['accent-ink','accent'], ['ink','track-bg'], ['ink-muted','surface']]) {
    const ratio = contrast(c[front], c[back]);
    assert.ok(ratio >= 4.5, `${front}/${back} contrast ${ratio.toFixed(2)}`);
  }
}
console.log('PASS: 4.5:1 for checked text/background pairs in both Manga palettes.');

const appSource = await readFile('ui/src/App.svelte', 'utf8');
const resizeSource = appSource.slice(appSource.indexOf('  function startResize('), appSource.indexOf('  onMount('));
const resizer = { tableMax: false, maxTableHeight: 420, tableHeight: 240, tableH: 240, dragResize: null, uiZoom: { css: 1 } };
vm.createContext(resizer);
vm.runInContext(stripTypeScriptTypes(resizeSource) + '\nObject.assign(globalThis, { startResize, moveResize, stopResize, resizeByKey });', resizer);
let capture;
const pointer = { button: 0, pointerId: 7, clientY: 400, currentTarget: { focus() {}, setPointerCapture(id) { capture = id; } } };
resizer.startResize(pointer);
assert.equal(capture, 7);
resizer.moveResize({pointerId: 3, clientY: 10});
assert.equal(resizer.tableH, 240);
resizer.moveResize({pointerId: 7, clientY: 10});
assert.equal(resizer.tableH, 420);
resizer.stopResize({pointerId: 7});
resizer.moveResize({pointerId: 7, clientY: 500});
assert.equal(resizer.tableH, 420);
let consumed = false;
resizer.resizeByKey({key: 'ArrowDown', preventDefault() { consumed = true; }, stopPropagation() {} });
assert.equal(consumed, true);
assert.equal(resizer.tableH, 216);
resizer.resizeByKey({key: 'Home', preventDefault() {}, stopPropagation() {} });
assert.equal(resizer.tableH, 120);
console.log('PASS: pointer capture, bounds, release and keyboard resizing logic.');
