import assert from 'node:assert/strict';
import { locusBlocks, locusComparisonTsv } from '../ui/src/lib/locus-compare.ts';
import { searchCommands } from '../ui/src/lib/commands.ts';

const first = {label: 'A', record: 'ctg1', recordLength: 900, start: 100, end: 200};
const second = {...first, label: 'B', start: 350, end: 550};
const one = {id: 1, name: 'f1', kind: 'CDS', start: 80, end: 130, strand: 1};
const joined = {id: 2, name: 'joined', kind: 'CDS', start: 110, end: 220, strand: -1,
  spans: [[180, 220, -1], [110, 125, -1]]};
const source = {id: 3, name: 'source', kind: 'source', start: 0, end: 900, strand: 0};
const shadow = {id: 4, name: 'parent', kind: 'gene', start: 80, end: 130, strand: 1, hasChild: true};
const blocks = locusBlocks([one, joined, source, shadow], first, 200);
assert.deepEqual(blocks.map(({left, width, strand}) => [left, width, strand]), [[0, 15, 1], [40, 10, -1], [5, 7.5, -1]]);
const table = locusComparisonTsv([first, second], [[one, joined, source], []]);
const lines = table.trimEnd().split('\n');
assert.match(lines[1], /^A\tctg1\t101\t200\t1\t81\t130\t\+\tCDS\tf1$/);
assert.match(lines[2], /^A\tctg1\t101\t200\t2\t111\t220\t-\tCDS\tjoined$/);
assert.match(lines[3], /^B\tctg1\t351\t550/);
assert.equal(lines.length, 4);
const commands = [
  {id: 'qc', label: 'Sample QC', desc: 'PCA and correlation'},
  {id: 'compare', label: 'Compare loci', desc: 'Bookmarks on one base-pair scale'},
];
assert.equal(searchCommands(commands, '   ').length, 2);
assert.deepEqual(searchCommands(commands, ' PCA  sample '), [commands[0]]);
assert.deepEqual(searchCommands(commands, 'bookmark compare'), [commands[1]]);
assert.deepEqual(searchCommands(commands, 'pca compare'), []);
console.log('PASS: shared locus scale, clipped compound features, TSV coordinates and analysis search.');
