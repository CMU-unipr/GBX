#!/bin/bash
# Validation on real, published RNA-seq data of Escherichia coli K-12 MG1655.
#
#   scripts/validation/real_data.sh WORKDIR GENOME.gb
#
# GENOME.gb: GenBank record NC_000913.3 with its sequence (U00096.3 is the same genome).
# Needs curl, sra-toolkit (vdb-validate, fasterq-dump), bowtie2, samtools, featureCounts, R with DESeq2.
#
# 1. PRJNA1076485 (GEO GSE255764; Leinberger et al. 2024, mSystems 9:e01060-24): single-end,
#    stranded, 4 conditions x 3 replicates (before and after 30 min of TisB toxin, 1 h and 2 h of recovery).
# 2. PRJNA793235 (GEO GSE192799): paired-end, stranded, 2 conditions x 3 replicates.
# To keep the run short, the first 3 million reads (1 million pairs) of each sample are aligned.
#
# Compared: GBX read counts with featureCounts (all three library types, every gene and sample),
# and GBX differential expression with DESeq2 (every pair of conditions, and the likelihood-ratio test).
set -euo pipefail
W=$1; G=$(realpath "$2"); ROOT=$(cd "$(dirname "$0")/../.." && pwd); mkdir -p "$W"; cd "$W"
S1="SRR27966605 SRR27966604 SRR27966603 SRR27966602 SRR27966601 SRR27966600 SRR27966599 SRR27966598 SRR27966597 SRR27966596 SRR27966595 SRR27966594"
C1="0h,0h,0h,30min,30min,30min,rec1h,rec1h,rec1h,rec2h,rec2h,rec2h"
S2="SRR17382839 SRR17382838 SRR17382837 SRR17382836 SRR17382835 SRR17382834"
C2="WT,WT,WT,AC,AC,AC"
python3 - "$G" <<'P'
import sys, re
t = open(sys.argv[1]).read(); name = t.split()[1]
seq = re.sub(r'[^a-z]', '', t[t.index('\nORIGIN'):].split('\n', 2)[2].split('//')[0])
open('ref.fa', 'w').write(f'>{name}\n{seq.upper()}\n')
P
[ -s ref.1.bt2 ] || bowtie2-build -q ref.fa ref
for run in $S1 $S2; do
  [ -s $run.bam.bai ] && continue
  curl -s -o $run.sra "https://sra-pub-run-odp.s3.amazonaws.com/sra/$run/$run"
  vdb-validate $run.sra 2>&1 | grep -q "is consistent"
  rm -rf fq; fasterq-dump --split-3 -O fq -t tmp $run.sra > /dev/null 2>&1
  if [ -s fq/${run}_2.fastq ]; then in="-u 1000000 -1 fq/${run}_1.fastq -2 fq/${run}_2.fastq"; else in="-u 3000000 -U fq/$run.fastq"; fi
  bowtie2 -p 2 --no-unal -x ref $in 2> $run.bowtie2.log | samtools sort -o $run.bam - && samtools index $run.bam
  rm -rf fq tmp $run.sra
done
cd "$ROOT"; cargo build -q --release -p locus-core --examples
bams() { for r in $1; do printf '%s ' "$W/$r.bam"; done; }
echo "== single-end: counts"; python3 scripts/validate_counts.py "$G" "$W/single" $(bams "$S1") | tail -3
echo "== paired-end: counts"; python3 scripts/validate_counts.py "$G" "$W/paired" $(bams "$S2") --paired | tail -3
echo "== single-end: statistics"; Rscript scripts/validation/real_data.R "$W/single/locus.forward.tsv" $C1 "$W/single/statistics.tsv"
echo "== paired-end: statistics"; Rscript scripts/validation/real_data.R "$W/paired/locus.reverse.tsv" $C2 "$W/paired/statistics.tsv"
