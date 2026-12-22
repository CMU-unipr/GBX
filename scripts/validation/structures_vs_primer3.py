#!/usr/bin/env python3
"""Hairpins and dimers of GBX against Primer3 (primer3-py) on random oligos.
cargo build --release -p locus-core --example structures; python3 scripts/validation/structures_vs_primer3.py"""
import random, subprocess, primer3, numpy as np
random.seed(3)
def oligo():
    n = random.randint(18, 25); s = ''.join(random.choice('ACGT') for _ in range(n))
    if random.random() < .3:  # planted hairpin or dimer
        k = random.randint(4, 7); s = s[:-k] + ''.join({'A':'T','C':'G','G':'C','T':'A'}[c] for c in reversed(s[2:2+k]))
    return s
pairs = [(oligo(), oligo()) for _ in range(3000)]
out = subprocess.run(['target/release/examples/structures'], input='\n'.join(' '.join(p) for p in pairs), capture_output=True, text=True).stdout.split('\n')
kw = dict(mv_conc=50, dv_conc=1.5, dntp_conc=.6, dna_conc=50)
rows = {k: [] for k in ('hairpin', 'self-dimer', 'dimer')}
for (a, b), l in zip(pairs, out):
    v = l.split('\t')[2:]; ref = (primer3.calc_hairpin(a, **kw), primer3.calc_homodimer(a, **kw), primer3.calc_heterodimer(a, b, **kw))
    for i, (k, r) in enumerate(zip(rows, ref)):
        rows[k].append((float(v[2*i]), float(v[2*i+1]) if v[2*i+1] != 'NA' else -99, r.dg/1000 if r.structure_found else 0, r.tm if r.structure_found else -99, a, b))
for k, r in rows.items():
    g, t, G, T = (np.array([x[i] for x in r]) for i in range(4)); ok = (t > -99) & (T > -99)
    hot = 47
    print(f'{k:10s} dG r={np.corrcoef(g, G)[0,1]:.3f} median|diff|={np.median(abs(g-G)):.2f} kcal/mol | Tm r={np.corrcoef(t[ok], T[ok])[0,1]:.3f} median|diff|={np.median(abs(t-T)[ok]):.1f} C | above {hot} C: GBX {(t>hot).sum()} Primer3 {(T>hot).sum()} both {((t>hot)&(T>hot)).sum()} of {len(r)}')
    for x in sorted(r, key=lambda x: -abs(x[0]-x[2]))[:3]: print('   largest dG difference:', x)
