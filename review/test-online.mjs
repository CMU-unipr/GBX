// Fingerprint of a protein and reading of the InterPro answer.
// `node review/test-online.mjs --network` also asks the real InterPro service.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { md5 } from '../ui/src/lib/md5.ts';
for (const n of [0, 1, 55, 56, 63, 64, 65, 310, 5000]) {
  const t = Array.from({ length: n }, (_, i) => 'ACDEFGHIKLMNPQRSTVWY'[(i * 7 + n) % 20]).join('');
  assert.equal(md5(t), createHash('md5').update(t).digest('hex').toUpperCase(), `length ${n}`);
}
const src = readFileSync('ui/src/lib/online.svelte.ts', 'utf8').replace(/^import .*$/gm, '').replace(/^export /gm, '');
const { parseMatches, blastUrl } = new Function('$state', 'md5', `${stripTypeScriptTypes(src)}; return { parseMatches, blastUrl };`)((x) => x, md5);
assert.match(blastUrl('blastx', 'b0002 thrA', 'ACGT'), /PROGRAM=blastx.*QUERY=%3Eb0002%20thrA%0AACGT/);
assert.deepEqual(parseMatches([{ signature: null }, { source: 'InterPro-N', signature: { accession: 'PF1' }, locations: [{ start: 1, end: 2 }] }]), []);
if (process.argv.includes('--network')) {
  // homoserine kinase of E. coli K-12
  const j = await (await fetch('https://www.ebi.ac.uk/interpro/matches/api/matches/09FC035645F9509D17D76D9DBA33C265')).json();
  const d = parseMatches(j.matches);
  assert.ok(/pfam/i.test(d[0].database) && d.some((x) => x.interpro), JSON.stringify(d[0]));
  console.log(d.filter((x) => /pfam/i.test(x.database)).map((x) => `${x.accession} ${x.name} ${x.start}-${x.end}`).join('; '));
}
console.log('PASS: protein fingerprint, BLAST address, InterPro matches');
