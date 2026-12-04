#!/usr/bin/env python3
"""Compare Locus counts with featureCounts on the same BAM files.

Usage: validate_counts.py GENOME OUTDIR BAM... [--paired]
Needs featureCounts (Subread) on PATH and `cargo` to run the Locus example.
Exit status 1 if any count differs.
"""
import os
import subprocess
import sys


def read_locus(path):
    rows = {}
    with open(path) as fh:
        header = fh.readline().rstrip("\n").split("\t")[1:]
        for line in fh:
            p = line.rstrip("\n").split("\t")
            rows[p[0]] = list(map(int, p[1:]))
    return header, rows


def read_fc(path):
    rows = {}
    with open(path) as fh:
        for line in fh:
            if line.startswith("#") or line.startswith("Geneid"):
                continue
            p = line.rstrip("\n").split("\t")
            rows[p[0]] = list(map(int, p[6:]))
    return rows


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    paired = "--paired" in sys.argv
    genome, outdir, bams = args[0], args[1], args[2:]
    os.makedirs(outdir, exist_ok=True)
    prefix = os.path.join(outdir, "locus")
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    subprocess.run(["cargo", "run", "-q", "--release", "-p", "locus-core", "--example", "count_bam", "--",
                    genome, prefix] + bams, check=True, cwd=root)
    bad = 0
    for s, lib in [(0, "unstranded"), (1, "forward"), (2, "reverse")]:
        fc_out = os.path.join(outdir, f"fc.{lib}.txt")
        cmd = ["featureCounts", "-F", "SAF", "-a", prefix + ".saf", "-s", str(s), "-o", fc_out, "-T", "2"]
        if paired:
            cmd += ["-p", "--countReadPairs"]
        subprocess.run(cmd + bams, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        names, locus = read_locus(f"{prefix}.{lib}.tsv")
        fc = read_fc(fc_out)
        diffs = 0
        total = 0
        for gene, vals in locus.items():
            ref = fc.get(gene)
            if ref is None:
                print(f"  {lib}: {gene} missing in featureCounts output")
                diffs += 1
                continue
            for j, (a, b) in enumerate(zip(vals, ref)):
                total += 1
                if a != b:
                    diffs += 1
                    if diffs <= 8:
                        print(f"  {lib}: {gene} {names[j]}: Locus {a} vs featureCounts {b}")
        sum_l = sum(sum(v) for v in locus.values())
        sum_f = sum(sum(v) for v in fc.values())
        print(f"{lib:10s}: {total} counts compared, {diffs} different; totals Locus {sum_l} vs featureCounts {sum_f}")
        bad += diffs
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
