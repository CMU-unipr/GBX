#!/usr/bin/env python3
"""Simulate bacterial RNA-seq reads from an annotated GenBank file and write
coordinate-sorted, indexed BAM files (needs samtools on PATH).

Design: two conditions with replicates; a fraction of genes changes between
conditions (known log2 fold changes are written to a truth table). Libraries
are stranded like dUTP/TruSeq ("reverse": read 1 on the antisense strand) or
unstranded. Reads carry substitutions, a few indels, some multi-mappers
(MAPQ 0, NH:i:2), antisense and intergenic noise, and reads spanning two
genes, so counting rules matter.

Usage:
  simulate_rnaseq.py GENOME.gbk OUTDIR [--reads N] [--paired] [--samples ctrl:3,stress:3]
                     [--library reverse|forward|unstranded] [--seed 1]
"""
import argparse
import math
import os
import random
import subprocess

from Bio import SeqIO

COMP = str.maketrans("ACGTN", "TGCAN")


def revcomp(s):
    return s.translate(COMP)[::-1]


def load(path):
    recs = list(SeqIO.parse(path, "genbank"))
    genes = []
    for ri, r in enumerate(recs):
        for f in r.features:
            if f.type not in ("CDS", "rRNA", "tRNA", "ncRNA", "tmRNA"):
                continue
            if "pseudo" in f.qualifiers:
                continue
            tag = f.qualifiers.get("locus_tag", [None])[0]
            if not tag:
                continue
            parts = [(int(p.start), int(p.end)) for p in f.location.parts]
            if any(e - s <= 0 for s, e in parts):
                continue
            start = min(s for s, _ in parts)
            end = max(e for _, e in parts)
            if end - start > len(r.seq) / 2:  # origin-crossing: skip in simulation
                continue
            genes.append(dict(rec=ri, tag=tag, kind=f.type, start=start, end=end,
                              strand=f.location.strand or 1))
    return recs, genes


def mutate(seq, rng, sub_rate=0.004):
    s = list(seq)
    for i in range(len(s)):
        if rng.random() < sub_rate:
            s[i] = rng.choice([b for b in "ACGT" if b != s[i]])
    return "".join(s)


def add_novel(a, recs, genes, seqs):
    """Unannotated transcripts: small RNAs in intergenic gaps and antisense RNAs
    inside genes. Written to novel_transcripts.tsv; reads are simulated for them
    like for genes."""
    rng = random.Random(a.seed + 1000)
    novel = []
    annotated = sorted((g["rec"], g["start"], g["end"]) for g in genes)
    gaps = []
    for ri in range(len(recs)):
        spans = sorted((s, e) for r, s, e in annotated if r == ri)
        prev = 0
        for s, e in spans:
            if s - prev >= 320:
                gaps.append((ri, prev, s))
            prev = max(prev, e)
    rng.shuffle(gaps)
    cds = [g for g in genes if g["kind"] == "CDS" and g["end"] - g["start"] > 600]
    rng.shuffle(cds)
    for k in range(a.novel):
        if k % 3 == 2 and cds:  # antisense RNA inside a CDS
            g = cds.pop()
            ln = rng.randint(120, 250)
            st = rng.randint(g["start"] + 50, g["end"] - ln - 50)
            novel.append(dict(rec=g["rec"], start=st, end=st + ln, strand=-g["strand"], cls="antisense", near=g["tag"]))
        elif gaps:
            ri, lo, hi = gaps.pop()
            ln = rng.randint(80, min(220, hi - lo - 80))
            st = rng.randint(lo + 40, hi - ln - 40)
            novel.append(dict(rec=ri, start=st, end=st + ln, strand=rng.choice([1, -1]), cls="intergenic", near=""))
    with open(os.path.join(a.outdir, f"{a.prefix}novel_transcripts.tsv"), "w") as fh:
        fh.write("id\trecord\tstart\tend\tstrand\tclass\tbase\tlog2fc_vs_first_condition\tnear\n")
        for i, n in enumerate(novel):
            base = math.exp(rng.gauss(1.0, 0.6))
            lfc = rng.choice([0, 0, 2, -2])
            tag = f"NOVEL_{i + 1}"
            fh.write(f"{tag}\t{recs[n['rec']].name}\t{n['start'] + 1}\t{n['end']}\t{'+' if n['strand'] > 0 else '-'}\t{n['cls']}\t{base:.3f}\t{lfc}\t{n['near']}\n")
            genes.append(dict(rec=n["rec"], tag=tag, kind="novel", start=n["start"], end=n["end"], strand=n["strand"], base=base, lfc=lfc))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("genome")
    ap.add_argument("outdir")
    ap.add_argument("--reads", type=int, default=150_000)
    ap.add_argument("--readlen", type=int, default=100)
    ap.add_argument("--paired", action="store_true")
    ap.add_argument("--samples", default="ctrl:3,stress:3")
    ap.add_argument("--library", default="reverse", choices=["reverse", "forward", "unstranded"])
    ap.add_argument("--prefix", default="")
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--novel", type=int, default=0,
                    help="add N transcripts that are not in the annotation (intergenic and antisense)")
    a = ap.parse_args()
    os.makedirs(a.outdir, exist_ok=True)
    rng = random.Random(a.seed)
    recs, genes = load(a.genome)
    seqs = [str(r.seq).upper() for r in recs]

    # baseline expression (log-normal); rRNA very high, as in real total RNA
    for g in genes:
        g["base"] = math.exp(rng.gauss(0, 1.3)) * (40 if g["kind"] == "rRNA" else 3 if g["kind"] == "tRNA" else 1)
        r = rng.random()
        g["lfc"] = 0.0 if r > 0.15 else rng.choice([-3, -2, -1.5, 1.5, 2, 3])
    with open(os.path.join(a.outdir, f"{a.prefix}truth.tsv"), "w") as fh:
        fh.write("locus_tag\tkind\tbase\tlog2fc_vs_first_condition\n")
        for g in genes:
            fh.write(f"{g['tag']}\t{g['kind']}\t{g['base']:.4f}\t{g['lfc']}\n")

    if a.novel:
        add_novel(a, recs, genes, seqs)

    plan = []
    # the first condition listed is the reference: fold changes apply to the others
    ref = a.samples.split(",")[0].split(":")[0]
    for part in a.samples.split(","):
        cond, n = part.split(":")
        for i in range(int(n)):
            plan.append((cond, i + 1))

    L = a.readlen
    for cond, rep in plan:
        name = f"{a.prefix}{cond}_{rep}"
        depth = a.reads * rng.uniform(0.7, 1.3)  # different library sizes
        weights = []
        for g in genes:
            w = g["base"] * (2 ** g["lfc"] if cond != ref else 1.0)
            w *= math.exp(rng.gauss(0, 0.15))  # biological noise
            weights.append(w * max(1, g["end"] - g["start"]))
        tot = sum(weights)
        lines = []
        qual = "I" * L
        n_reads = int(depth)
        for k in range(n_reads):
            u = rng.random()
            frag = int(min(400, max(L + 20, rng.gauss(220, 40)))) if a.paired else L
            if u < 0.88:
                g = rng.choices(genes, weights=weights)[0] if k % 50 else genes[rng.randrange(len(genes))]
                ri = g["rec"]
                lo, hi = g["start"] - 30, g["end"] + 30 - frag
                if hi <= lo:
                    hi = lo + 1
                pos = rng.randint(max(0, lo), max(0, min(hi, len(seqs[ri]) - frag)))
                tstrand = g["strand"]
                if rng.random() < 0.03:
                    tstrand = -tstrand  # antisense transcription
            else:  # intergenic / background
                ri = rng.choices(range(len(recs)), weights=[len(x) for x in seqs])[0]  # by length
                if len(seqs[ri]) <= frag + 1:
                    continue
                pos = rng.randint(0, len(seqs[ri]) - frag - 1)
                tstrand = rng.choice([1, -1])
            seq = seqs[ri]
            if pos + frag > len(seq):
                continue
            fragment = seq[pos:pos + frag]
            multi = rng.random() < 0.02
            mapq = 0 if multi else rng.choice([60, 60, 60, 42, 23])
            nh = 2 if multi else 1
            # which genomic strand does read 1 come from?
            if a.library == "unstranded":
                r1_reverse = rng.random() < 0.5
            elif a.library == "reverse":
                r1_reverse = tstrand > 0
            else:
                r1_reverse = tstrand < 0
            qn = f"{name}.{k}"
            rname = recs[ri].name
            if not a.paired:
                rs = mutate(fragment, rng)
                cigar = f"{L}M"
                if rng.random() < 0.01:  # small deletion in the read
                    d = rng.randint(1, 3)
                    cut = rng.randint(20, L - 20)
                    rs = fragment[:cut] + fragment[cut + d:] + seq[pos + L:pos + L + d]
                    rs = rs[:L]
                    cigar = f"{cut}M{d}D{L - cut}M"
                    if pos + L + d > len(seq):
                        continue
                elif rng.random() < 0.01:  # small insertion
                    cut = rng.randint(20, L - 20)
                    rs = fragment[:cut] + "A" + fragment[cut:L - 1]
                    cigar = f"{cut}M1I{L - cut - 1}M"
                flag = 16 if r1_reverse else 0
                lines.append(f"{qn}\t{flag}\t{rname}\t{pos + 1}\t{mapq}\t{cigar}\t*\t0\t0\t{rs}\t{qual}\tNH:i:{nh}")
            else:
                left = mutate(fragment[:L], rng)
                right = mutate(fragment[-L:], rng)
                lpos, rpos = pos + 1, pos + frag - L + 1
                # read 1 is the left mate when it is on the forward strand
                if not r1_reverse:
                    f1, f2 = 1 | 2 | 32 | 64, 1 | 2 | 16 | 128
                    p1, p2, s1, s2 = lpos, rpos, left, right
                else:
                    f1, f2 = 1 | 2 | 16 | 64, 1 | 2 | 32 | 128
                    p1, p2, s1, s2 = rpos, lpos, right, left
                t1 = frag if p1 < p2 else -frag
                lines.append(f"{qn}\t{f1}\t{rname}\t{p1}\t{mapq}\t{L}M\t=\t{p2}\t{t1}\t{s1}\t{qual}\tNH:i:{nh}")
                lines.append(f"{qn}\t{f2}\t{rname}\t{p2}\t{mapq}\t{L}M\t=\t{p1}\t{-t1}\t{s2}\t{qual}\tNH:i:{nh}")
        sam = os.path.join(a.outdir, f"{name}.sam")
        with open(sam, "w") as fh:
            fh.write("@HD\tVN:1.6\tSO:unsorted\n")
            for r in recs:
                fh.write(f"@SQ\tSN:{r.name}\tLN:{len(r.seq)}\n")
            fh.write(f"@RG\tID:{name}\tSM:{name}\n")
            fh.write("\n".join(lines) + "\n")
        bam = os.path.join(a.outdir, f"{name}.bam")
        subprocess.run(["samtools", "sort", "-@", "2", "-o", bam, sam], check=True)
        subprocess.run(["samtools", "index", bam], check=True)
        os.remove(sam)
        print(f"{bam}: {len(lines)} records")


if __name__ == "__main__":
    main()
