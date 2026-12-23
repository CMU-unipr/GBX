# Compares GBX "Search the genes in my database" with NCBI blastp on the same query and database.
# Needs the dev server (port 7878), BLAST+ and two protein sets: here E. coli K-12 MG1655 (NC_000913,
# opened as /tmp/real/ecoli_k12.gb) against the proteins of Salmonella Typhimurium LT2 (NC_003197.2,
# saved as /tmp/salm.faa from NCBI efetch rettype=fasta_cds_aa). Result of 23 Dec 2026, E <= 1e-5:
# 4,318 queries; hit in both 3,616, only GBX 21, only BLAST 13 (all below 51 bits);
# same best hit 98.8%; identity r = 0.999; bit score r = 0.992; at E <= 1e-30: 3,276 vs 3,327 genes.
import sys,time,subprocess,json,math;sys.path.insert(0,'/tmp')
from apicall import call
import glob
q=call('open_path',{'path':'/tmp/real/ecoli_k12.gb'})['id']
open('/tmp/q.faa','w').write(call('export_set',{'genomeId':q,'what':'proteins'})['text'])
import shutil; shutil.copy('/tmp/salm.faa','/tmp/db.faa')
t0=time.time(); r=call('db_search',{'genomeId':q,'dbPath':'/tmp/db.faa','evalue':1e-5,'maxHits':5}); tg=time.time()-t0
subprocess.run('makeblastdb -in /tmp/db.faa -dbtype prot -out /tmp/bdb >/dev/null',shell=True,check=True)
t0=time.time(); subprocess.run('blastp -query /tmp/q.faa -db /tmp/bdb -evalue 1e-5 -outfmt "6 std qlen slen" -max_target_seqs 5 -num_threads 2 -out /tmp/b.tsv',shell=True,check=True); tb=time.time()-t0
B={}
for l in open('/tmp/b.tsv'):
    c=l.split('\t'); 
    if c[0] not in B: B[c[0]]=(c[1],float(c[2]),float(c[10]),float(c[11]))
G={x['label']:(x['hits'][0]['hit'],x['hits'][0]['identity'],x['hits'][0]['evalue'],x['hits'][0]['bits']) for x in r['rows'] if x['hits']}
qs=[x['label'] for x in r['rows']]
print('queries',len(qs),'| GBX %.0f s, hits %d | blastp %.0f s, hits %d'%(tg,len(G),tb,len(B)))
both=[k for k in qs if k in G and k in B]; print('hit in both',len(both),'only GBX',sum(k in G and k not in B for k in qs),'only BLAST',sum(k in B and k not in G for k in qs))
same=[k for k in both if G[k][0]==B[k][0]]; print('same best hit: %d of %d (%.1f%%)'%(len(same),len(both),100*len(same)/len(both)))
def corr(a,b):
    n=len(a);ma=sum(a)/n;mb=sum(b)/n
    return sum((x-ma)*(y-mb) for x,y in zip(a,b))/math.sqrt(sum((x-ma)**2 for x in a)*sum((y-mb)**2 for y in b))
print('bit score r=%.4f, median ratio GBX/BLAST=%.3f'%(corr([G[k][3] for k in same],[B[k][3] for k in same]),sorted(G[k][3]/B[k][3] for k in same)[len(same)//2]))
print('identity r=%.4f, mean abs diff=%.2f'%(corr([G[k][1] for k in same],[B[k][1] for k in same]),sum(abs(G[k][1]-B[k][1]) for k in same)/len(same)))
ob=[B[k] for k in qs if k in B and k not in G]; og=[G[k] for k in qs if k in G and k not in B]
print('only-BLAST hits: median bits',sorted(x[3] for x in ob)[len(ob)//2] if ob else None,'max',max((x[3] for x in ob),default=None),'| only-GBX: median bits',sorted(x[3] for x in og)[len(og)//2] if og else None)
diff=[k for k in both if G[k][0]!=B[k][0]]; print('different best hit, first 5:',[(k,G[k][0],round(G[k][3]),B[k][0],round(B[k][3])) for k in diff[:5]])
# strict threshold used by default
for thr in (1e-30,):
    g=sum(1 for k in G if G[k][2]<=thr); b=sum(1 for k in B if B[k][2]<=thr); gb=sum(1 for k in both if G[k][2]<=thr and B[k][2]<=thr)
    print('at E<=1e-30: GBX',g,'BLAST',b,'both',gb)
json.dump({'G':G,'B':B},open('/tmp/blastcmp.json','w'))
