#!/usr/bin/env python3
"""Compare GBX differential expression (/tmp/gbx_de.tsv) with DESeq2 (/tmp/deseq2_de.tsv)
and the simulation truth. See scripts/deseq2_reference.R and examples/de_counts.rs."""
import math
def read(p):
    d={}
    for l in open(p).readlines()[1:]:
        x=l.rstrip('\n').split('\t'); f=lambda v: None if v in ('NA','') else float(v)
        d[x[0]]=dict(bm=f(x[1]),lfc=f(x[2]),se=f(x[3]),p=f(x[4]),q=f(x[5]))
    return d
g=read('/tmp/gbx_de.tsv'); r=read('/tmp/deseq2_de.tsv')
truth={l.split('\t')[0]:float(l.split('\t')[3]) for l in open('/home/claude/rnaseq_de/truth.tsv').readlines()[1:]}
common=[k for k in g if r[k]['lfc'] is not None and g[k]['bm']>5]
def corr(a,b):
    n=len(a); ma=sum(a)/n; mb=sum(b)/n
    return sum((x-ma)*(y-mb) for x,y in zip(a,b))/math.sqrt(sum((x-ma)**2 for x in a)*sum((y-mb)**2 for y in b))
lp=[k for k in common if g[k]['p'] and r[k]['p']]
print('-log10 p corr %.4f' % corr([-math.log10(max(g[k]['p'],1e-300)) for k in lp],[-math.log10(max(r[k]['p'],1e-300)) for k in lp]))
nulls=[k for k in lp if truth.get(k,0)==0]
print('null genes p<0.05: GBX %.3f DESeq2 %.3f' % (sum(g[k]['p']<0.05 for k in nulls)/len(nulls), sum(r[k]['p']<0.05 for k in nulls)/len(nulls)))
for thr in (0.05,0.1):
    sg={k for k in g if g[k]['q'] is not None and g[k]['q']<thr}; sr={k for k in r if r[k]['q'] is not None and r[k]['q']<thr}
    tp=lambda s: sum(1 for k in s if truth.get(k,0)!=0)
    print(f'FDR<{thr}: GBX {len(sg)} (false {len(sg)-tp(sg)}) DESeq2 {len(sr)} (false {len(sr)-tp(sr)}) both {len(sg&sr)}')
