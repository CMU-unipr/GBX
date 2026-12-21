#!/usr/bin/env python3
"""Compare the GBX similarity search with NCBI BLAST+ (blastp and blastn).

Usage:
  cargo run --release -p locus-dev &           # GBX engine on http://127.0.0.1:7878 (run from the repository root)
  python3 scripts/compare_blast.py QUERY.gb TARGET.gb [N_PROTEINS] [N_GENES] [OUTDIR]

QUERY.gb and TARGET.gb are GenBank files with sequence (e.g. NC_000913.3 and NC_003197.2).
Needs makeblastdb, blastp and blastn on PATH. Random genes are drawn with a fixed seed.
Prints: queries with hits, same best hit, BLAST hits recovered, bit-score ratio, run times.
"""
import json
import os
import random
import re
import statistics
import subprocess
import sys
import time
import urllib.request

API = "http://127.0.0.1:7878/api/"


def call(cmd, args):
    req = urllib.request.Request(API + cmd, data=json.dumps(args).encode(), headers={"Content-Type": "application/json"})
    return json.load(urllib.request.urlopen(req))


def genome_fasta(gb_path, out):
    txt = open(gb_path).read()
    recs = re.split(r"\n//", txt)
    with open(out, "w") as fh:
        for r in recs:
            m = re.search(r"^LOCUS\s+(\S+)", r, re.M)
            if not m or "\nORIGIN" not in r:
                continue
            seq = re.sub(r"[^acgtnACGTN]", "", r.split("\nORIGIN", 1)[1])
            fh.write(f">{m.group(1)}\n{seq}\n")


def main():
    q_gb, t_gb = sys.argv[1], sys.argv[2]
    n_prot = int(sys.argv[3]) if len(sys.argv) > 3 else 200
    n_gene = int(sys.argv[4]) if len(sys.argv) > 4 else 60
    out = sys.argv[5] if len(sys.argv) > 5 else "blast_comparison"
    os.makedirs(out, exist_ok=True)
    q = call("open_path", {"path": os.path.abspath(q_gb)})
    t = call("open_path", {"path": os.path.abspath(t_gb)})
    cds_q = [r["id"] for r in call("list_features", {"genomeId": q["id"]}) if r["kind"] == "CDS"]
    cds_t = [r["id"] for r in call("list_features", {"genomeId": t["id"]}) if r["kind"] == "CDS"]
    random.seed(1)
    pick = random.sample(cds_q, n_prot)
    # FASTA files from GBX itself (headers start with the locus tag)
    open(f"{out}/target.faa", "w").write(call("features_fasta", {"genomeId": t["id"], "ids": cds_t, "molecule": "protein"})["fasta"])
    open(f"{out}/query.faa", "w").write(call("features_fasta", {"genomeId": q["id"], "ids": pick, "molecule": "protein"})["fasta"])
    open(f"{out}/query.fna", "w").write(call("features_fasta", {"genomeId": q["id"], "ids": pick[:n_gene], "molecule": "dna"})["fasta"])
    genome_fasta(t_gb, f"{out}/target.fna")
    subprocess.run(["makeblastdb", "-in", f"{out}/target.faa", "-dbtype", "prot", "-out", f"{out}/tprot"], check=True, capture_output=True)
    subprocess.run(["makeblastdb", "-in", f"{out}/target.fna", "-dbtype", "nucl", "-out", f"{out}/tnucl"], check=True, capture_output=True)
    fmt = "6 qseqid sseqid pident length qstart qend sstart send evalue bitscore"

    for mol, ids, prog, db, fa in (("protein", pick, ["blastp"], "tprot", "query.faa"), ("dna", pick[:n_gene], ["blastn", "-task", "blastn"], "tnucl", "query.fna")):
        t0 = time.time()
        g = call("homology_search", {"genomeId": q["id"], "ids": ids, "molecule": mol, "targets": [t["id"]], "evalue": 1e-5, "maxHits": 20})
        t_gbx = time.time() - t0
        t0 = time.time()
        res = subprocess.run(prog + ["-query", f"{out}/{fa}", "-db", f"{out}/{db}", "-evalue", "1e-5", "-outfmt", fmt, "-max_target_seqs", "20", "-num_threads", "2"], check=True, capture_output=True, text=True).stdout
        t_blast = time.time() - t0
        blast = {}
        for line in res.splitlines():
            f = line.split("\t")
            s0, s1 = sorted((int(f[6]), int(f[7])))
            rows = blast.setdefault(f[0], [])
            # proteins: one hit per query-subject pair (BLAST+ may list several HSPs)
            if mol == "protein" and any(r["subject"] == f[1] for r in rows):
                continue
            rows.append(dict(subject=f[1], start=s0, end=s1, evalue=float(f[8]), bits=float(f[9])))
        both = same = found = total = 0
        ratios = []
        for qq in g["queries"]:
            hits, bh = qq["hits"], sorted(blast.get(qq["label"], []), key=lambda x: x["evalue"])
            total += len(bh)
            if mol == "protein":
                tags = {h["locusTag"] for h in hits}
                found += sum(1 for x in bh if x["subject"] in tags)
            else:
                found += sum(1 for x in bh if any(min(h["end"], x["end"]) - max(h["start"] + 1, x["start"]) > 0 for h in hits))
            if hits and bh:
                both += 1
                top = hits[0]
                ok = top["locusTag"] == bh[0]["subject"] if mol == "protein" else min(top["end"], bh[0]["end"]) - max(top["start"] + 1, bh[0]["start"]) > 0.5 * (bh[0]["end"] - bh[0]["start"])
                same += ok
                ratios.append(top["bits"] / bh[0]["bits"])
        print(f"{mol}: queries {len(ids)}, with hits in both {both}, same best hit {same}, BLAST hits found by GBX {found}/{total}, "
              f"median bit-score ratio {statistics.median(ratios):.3f}, time GBX {t_gbx:.1f} s, BLAST+ {t_blast:.1f} s")
        json.dump(g, open(f"{out}/gbx_{mol}.json", "w"))
        open(f"{out}/blast_{mol}.tsv", "w").write(res)


if __name__ == "__main__":
    main()
