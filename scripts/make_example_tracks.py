#!/usr/bin/env python3
"""Make example user tracks for the GBX example genome.

example_variants.vcf : a handful of mutations of each effect type (as a mutant
                       strain called against the reference would give)
example_regions.bed  : the simulated unannotated transcripts, as a BED file
example_signal.bedgraph : a smooth synthetic 'ChIP-seq like' signal with peaks
                       upstream of a few genes
"""
import random, sys, os
from Bio import SeqIO

here = sys.argv[1] if len(sys.argv) > 1 else 'testdata/example'
recs = list(SeqIO.parse(os.path.join(here, 'example_genome.gbk'), 'genbank'))
rnd = random.Random(11)
code = {}
bases = 'TCAG'
aas = 'FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG'
i = 0
for a in bases:
    for b in bases:
        for c in bases:
            code[a + b + c] = aas[i]; i += 1
comp = str.maketrans('ACGT', 'TGCA')

out = []
rec = recs[0]
seq = str(rec.seq).upper()
cds = [f for f in rec.features if f.type == 'CDS' and len(f.location.parts) == 1]
rnd.shuffle(cds)

def coding(f):
    s = f.location.extract(rec.seq)
    return str(s).upper()

def genome_pos(f, i):  # 0-based index in CDS -> genome 0-based
    if f.location.strand == 1:
        return int(f.location.start) + i
    return int(f.location.end) - 1 - i

wanted = ['synonymous', 'missense', 'missense', 'nonsense', 'frameshift', 'frameshift_ins', 'inframe_del', 'start_lost']
used = set()
for kind, f in zip(wanted, cds):
    s = coding(f)
    n = len(s) // 3
    if kind == 'start_lost':
        ci = 0
    else:
        ci = rnd.randrange(5, n - 5)
    cod = s[ci * 3:ci * 3 + 3]
    if kind in ('synonymous', 'missense', 'nonsense', 'start_lost'):
        found = None
        for p in ([2, 0, 1] if kind == 'synonymous' else [0, 1, 2]):
            for b in 'ACGT':
                if b == cod[p]:
                    continue
                new = cod[:p] + b + cod[p + 1:]
                aa0, aa1 = code[cod], code[new]
                ok = (kind == 'synonymous' and aa0 == aa1) or (kind == 'missense' and aa1 not in (aa0, '*') and aa0 != '*') or (kind == 'nonsense' and aa1 == '*' and aa0 != '*') or (kind == 'start_lost' and aa1 != 'M')
                if ok:
                    found = (p, b); break
            if found:
                break
        if not found:
            continue
        p, b = found
        gp = genome_pos(f, ci * 3 + p)
        ref = seq[gp]
        alt = b if f.location.strand == 1 else b.translate(comp)
        out.append((gp, ref, alt))
    elif kind == 'frameshift':
        gp = genome_pos(f, ci * 3 + 1)
        out.append((gp - 1, seq[gp - 1:gp + 1], seq[gp - 1]))  # 1 bp deletion
    elif kind == 'frameshift_ins':
        gp = genome_pos(f, ci * 3 + 1)
        out.append((gp, seq[gp], seq[gp] + 'A'))
    elif kind == 'inframe_del':
        gp = genome_pos(f, ci * 3)
        out.append((gp - 1, seq[gp - 1:gp + 3], seq[gp - 1]))
# upstream and intergenic SNPs
for f in cds[10:12]:
    gp = int(f.location.start) - 12 if f.location.strand == 1 else int(f.location.end) + 11
    ref = seq[gp]; alt = 'A' if ref != 'A' else 'G'
    out.append((gp, ref, alt))
out.sort()
with open(os.path.join(here, 'example_variants.vcf'), 'w') as fh:
    fh.write('##fileformat=VCFv4.2\n##source=GBX example (synthetic mutant strain)\n')
    fh.write('##INFO=<ID=DP,Number=1,Type=Integer,Description="Total read depth">\n##INFO=<ID=AF,Number=A,Type=Float,Description="Allele frequency">\n')
    fh.write(f'##contig=<ID={rec.id},length={len(rec)}>\n#CHROM\tPOS\tID\tREF\tALT\tQUAL\tFILTER\tINFO\n')
    for gp, ref, alt in out:
        dp = rnd.randrange(30, 90)
        af = 1.0 if rnd.random() < 0.75 else round(rnd.uniform(0.3, 0.7), 2)
        fh.write(f'{rec.id}\t{gp + 1}\t.\t{ref}\t{alt}\t{rnd.randrange(200, 900)}\tPASS\tDP={dp};AF={af}\n')

# BED of the unannotated transcripts
with open(os.path.join(here, 'simulated_unannotated_transcripts.tsv')) as fh, open(os.path.join(here, 'example_regions.bed'), 'w') as o:
    o.write('track name="simulated unannotated transcripts"\n')
    next(fh)
    for line in fh:
        t = line.rstrip('\n').split('\t')
        o.write(f'{t[1]}\t{int(t[2]) - 1}\t{t[3]}\t{t[0]}\t0\t{t[4]}\n')

# bedGraph signal: background noise + peaks before 8 genes
with open(os.path.join(here, 'example_signal.bedgraph'), 'w') as o:
    o.write('track type=bedGraph name="example ChIP signal"\n')
    for r in recs:
        L = len(r)
        peaks = []
        genes = [f for f in r.features if f.type == 'CDS']
        for f in genes[::6]:
            c = int(f.location.start) - 60 if f.location.strand == 1 else int(f.location.end) + 60
            peaks.append((c, rnd.uniform(8, 30)))
        step = 50
        for a in range(0, L, step):
            v = 1 + rnd.random() * 0.8
            for c, h in peaks:
                d = (a + step / 2 - c) / 120
                v += h * pow(2.718, -d * d)
            o.write(f'{r.id}\t{a}\t{min(L, a + step)}\t{v:.2f}\n')
print(len(out), 'variants')
