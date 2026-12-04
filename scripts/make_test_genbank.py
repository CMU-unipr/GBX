#!/usr/bin/env python3
"""Generate a synthetic multi-record GenBank file resembling an NCBI
bacterial assembly: a circular chromosome, plasmids and draft contigs, with
gene/CDS pairs, rRNA, tRNA, pseudogenes, a ribosomal-slippage join, a feature
crossing the origin, and valid /translation qualifiers.

Usage: make_test_genbank.py OUTPUT [--scale small|large] [--seed N]
"""
import argparse
import random
import textwrap

CODE = "FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG"
BASES = "TCAG"
CODONS = [a + b + c for a in BASES for b in BASES for c in BASES]
SENSE = [c for c, aa in zip(CODONS, CODE) if aa != "*"]
TABLE = dict(zip(CODONS, CODE))
COMP = str.maketrans("ACGTN", "TGCAN")

GENES = ["dnaA", "dnaN", "recF", "gyrB", "rpoB", "rpoC", "ftsZ", "murA", "secA", "groL",
         "dnaK", "tufA", "fusA", "rplB", "rpsL", "atpA", "atpD", "nuoA", "sdhA", "gltA",
         "acnB", "icd", "sucA", "pykF", "pfkA", "gapA", "eno", "pgk", "tpiA", "zwf",
         "lacZ", "lacY", "araC", "trpE", "hisG", "leuA", "ilvB", "thrA", "metE", "cysK"]
PRODUCTS = ["DNA replication initiator protein", "DNA polymerase III subunit beta",
            "DNA gyrase subunit B", "DNA-directed RNA polymerase subunit beta",
            "cell division protein FtsZ", "chaperonin GroEL", "elongation factor Tu",
            "ABC transporter ATP-binding protein", "LysR family transcriptional regulator",
            "MFS transporter", "hypothetical protein", "hypothetical protein",
            "hypothetical protein", "glycosyltransferase family 2 protein",
            "two-component system sensor histidine kinase", "response regulator",
            "NADH-quinone oxidoreductase subunit A", "succinate dehydrogenase flavoprotein subunit",
            "50S ribosomal protein L2", "30S ribosomal protein S12", "outer membrane protein",
            "TonB-dependent receptor", "methyl-accepting chemotaxis protein",
            "flagellar motor switch protein FliG", "beta-galactosidase", "IS3 family transposase"]


def revcomp(s):
    return s.translate(COMP)[::-1]


def translate(nt):
    p = [TABLE.get(nt[i:i + 3], "X") for i in range(0, len(nt) - 2, 3)]
    if p and nt[:3] in ("ATG", "GTG", "TTG"):
        p[0] = "M"
    s = "".join(p)
    return s[:-1] if s.endswith("*") else s


def rand_dna(rng, n, gc=0.51):
    w = [(1 - gc) / 2, gc / 2, gc / 2, (1 - gc) / 2]
    return "".join(rng.choices("ACGT", weights=w, k=n))


def cds_seq(rng, n_codons):
    start = rng.choices(["ATG", "GTG", "TTG"], weights=[90, 8, 2])[0]
    body = "".join(rng.choice(SENSE) for _ in range(n_codons - 2))
    return start + body + rng.choice(["TAA", "TAG", "TGA"])


def fmt_qual(key, value, quote=True):
    if value is None:
        return [" " * 21 + "/" + key]
    text = f'/{key}="{value}"' if quote else f"/{key}={value}"
    if key == "translation":
        lines = [text[i:i + 58] for i in range(0, len(text), 58)]
    else:
        lines = textwrap.wrap(text, 58, break_long_words=True, break_on_hyphens=False)
    return [" " * 21 + l for l in lines]


def fmt_feature(kind, loc, quals):
    out = []
    loc_lines = textwrap.wrap(loc, 58, break_long_words=True) or [loc]
    out.append("     " + kind.ljust(16) + loc_lines[0])
    for l in loc_lines[1:]:
        out.append(" " * 21 + l)
    for k, v, q in quals:
        out.extend(fmt_qual(k, v, q))
    return out


class Builder:
    def __init__(self, rng, prefix):
        self.rng = rng
        self.seq = []
        self.pos = 0
        self.feats = []
        self.prefix = prefix
        self.n = 0

    def add(self, s):
        self.seq.append(s)
        self.pos += len(s)

    def tag(self):
        self.n += 1
        return f"{self.prefix}_{self.n * 5:05d}"

    def gene(self, kind="CDS", pseudo=False):
        rng = self.rng
        strand = rng.choice([1, -1])
        tag = self.tag()
        name = rng.choice(GENES) if rng.random() < 0.3 else None
        if kind == "CDS":
            nt = cds_seq(rng, rng.randint(80, 900))
        elif kind == "rRNA":
            nt = rand_dna(rng, rng.choice([1542, 2904, 120]))
        else:  # tRNA
            nt = rand_dna(rng, rng.randint(72, 90))
        a = self.pos + 1
        self.add(nt if strand == 1 else revcomp(nt))
        b = self.pos
        loc = f"{a}..{b}" if strand == 1 else f"complement({a}..{b})"
        gq = []
        if name:
            gq.append(("gene", name, True))
        gq.append(("locus_tag", tag, True))
        if pseudo:
            gq.append(("pseudo", None, False))
        self.feats.append(("gene", loc, gq))
        q = list(gq)
        if kind == "CDS":
            if pseudo:
                q.append(("note", "frameshifted; internal stop", True))
                q.append(("product", rng.choice(PRODUCTS), True))
            else:
                q += [("inference", "COORDINATES: ab initio prediction:GeneMarkS-2+", True),
                      ("codon_start", "1", False), ("transl_table", "11", False),
                      ("product", rng.choice(PRODUCTS), True),
                      ("protein_id", f"WP_{rng.randint(10**8, 10**9 - 1):09d}.1", True),
                      ("translation", translate(nt), True)]
        elif kind == "rRNA":
            q.append(("product", {1542: "16S ribosomal RNA", 2904: "23S ribosomal RNA",
                                  120: "5S ribosomal RNA"}[len(nt)], True))
        else:
            aa = rng.choice(["Ala", "Gly", "Leu", "Met", "Ser", "Thr", "Val"])
            q.append(("product", f"tRNA-{aa}", True))
            q.append(("anticodon", f"(pos:{a + 33}..{a + 35},aa:{aa},seq:cag)", False))
        self.feats.append((kind if not pseudo else "CDS", loc, q))

    def slippage(self):
        """prfB-like CDS: +1 ribosomal frameshift, one base skipped by the join
        (as in E. coli prfB: join(..3033283,3033285..))."""
        rng = self.rng
        tag = self.tag()
        p1 = cds_seq(rng, 26)[:-3]  # no stop
        p2 = "".join(rng.choice(SENSE) for _ in range(300)) + "TAA"
        a = self.pos + 1
        self.add(p1 + "C" + p2)
        j1 = f"{a}..{a + len(p1) - 1}"
        j2 = f"{a + len(p1) + 1}..{self.pos}"
        loc = f"join({j1},{j2})"
        q = [("gene", "prfB", True), ("locus_tag", tag, True)]
        self.feats.append(("gene", f"{a}..{self.pos}", q))
        self.feats.append(("CDS", loc, q + [
            ("ribosomal_slippage", None, False), ("codon_start", "1", False),
            ("transl_table", "11", False), ("product", "peptide chain release factor 2", True),
            ("translation", translate(p1 + p2), True)]))

    def other(self):
        rng = self.rng
        n = rng.randint(30, 400)
        a = self.pos + 1
        self.add(rand_dna(rng, n))
        kind = rng.choice(["misc_feature", "repeat_region", "regulatory", "mobile_element"])
        q = {"misc_feature": [("note", "putative riboswitch", True)],
             "repeat_region": [("rpt_family", "REP", True)],
             "regulatory": [("regulatory_class", "promoter", True)],
             "mobile_element": [("mobile_element_type", "insertion sequence:IS1", True)]}[kind]
        self.feats.append((kind, f"{a}..{self.pos}", q))

    def build(self, target, rrna=False):
        rng = self.rng
        if rrna:
            for k in ("rRNA", "rRNA", "tRNA", "rRNA"):
                self.add(rand_dna(rng, rng.randint(20, 120)))
                self.gene(k)
            self.add(rand_dna(rng, 80))
            self.slippage()
        while self.pos < target:
            self.add(rand_dna(rng, rng.randint(5, 250)))
            r = rng.random()
            if r < 0.86:
                self.gene("CDS")
            elif r < 0.90:
                self.gene("tRNA")
            elif r < 0.92:
                self.gene("CDS", pseudo=True)
            elif r < 0.925:
                self.slippage()
            else:
                self.other()
        self.add(rand_dna(rng, 100))
        return "".join(self.seq)


def write_record(out, name, acc, definition, seq, feats, circular):
    topo = "circular" if circular else "linear"
    out.append(f"LOCUS       {name:<16} {len(seq):>11} bp    DNA     {topo:<8} BCT 01-DEC-2026")
    for i, l in enumerate(textwrap.wrap(definition + ".", 67)):
        out.append(("DEFINITION  " if i == 0 else " " * 12) + l)
    out.append(f"ACCESSION   {acc}")
    out.append(f"VERSION     {acc}.1")
    out.append("KEYWORDS    WGS; RefSeq.")
    out.append("SOURCE      Testus syntheticus")
    out.append("  ORGANISM  Testus syntheticus")
    out.append("            Bacteria; Pseudomonadota; Gammaproteobacteria; Testales.")
    out.append("FEATURES             Location/Qualifiers")
    out.extend(fmt_feature("source", f"1..{len(seq)}", [
        ("organism", "Testus syntheticus", True), ("mol_type", "genomic DNA", True),
        ("strain", "LOCUS-1", True)]))
    for f in feats:
        out.extend(fmt_feature(*f))
    out.append("ORIGIN")
    s = seq.lower()
    for i in range(0, len(s), 60):
        chunk = " ".join(s[j:j + 10] for j in range(i, min(i + 60, len(s)), 10))
        out.append(f"{i + 1:>9} {chunk}")
    out.append("//")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("output")
    ap.add_argument("--scale", choices=["small", "large"], default="large")
    ap.add_argument("--seed", type=int, default=7)
    a = ap.parse_args()
    rng = random.Random(a.seed)
    if a.scale == "small":
        plan = [("chromosome", 60_000, True, True), ("plasmid", 8_000, True, False),
                ("contig", 3_000, False, False), ("contig", 2_500, False, False)]
    else:
        plan = [("chromosome", 3_200_000, True, True), ("plasmid", 95_000, True, False),
                ("plasmid", 12_000, True, False)] + \
               [("contig", rng.randint(2_000, 60_000), False, False) for _ in range(30)]
    out = []
    ci = 0
    for i, (kind, size, circ, rrna) in enumerate(plan):
        b = Builder(rng, f"TSY{i + 1:02d}")
        wrap = None
        if kind == "plasmid":
            # a CDS crossing the origin: its 3' part opens the sequence,
            # its 5' part closes it
            wrap = cds_seq(rng, 120)
            cut = 150
            b.add(wrap[cut:])
        seq = b.build(size, rrna)
        feats = list(b.feats)
        if wrap:
            seq += wrap[:cut]
            L = len(seq)
            loc = f"join({L - cut + 1}..{L},1..{len(wrap) - cut})"
            tag = b.tag()
            feats.insert(0, ("gene", loc, [("locus_tag", tag, True)]))
            feats.insert(1, ("CDS", loc, [("locus_tag", tag, True), ("codon_start", "1", False),
                                          ("transl_table", "11", False),
                                          ("product", "replication protein RepA", True),
                                          ("translation", translate(wrap), True)]))
        if kind == "chromosome":
            name, definition = "NZ_TSY010000001", "Testus syntheticus strain LOCUS-1 chromosome, complete genome"
        elif kind == "plasmid":
            name = f"NZ_TSY01000000{i + 1}"
            definition = f"Testus syntheticus strain LOCUS-1 plasmid p{i}, complete sequence"
        else:
            ci += 1
            name = f"NZ_TSY0100{i + 1:05d}"
            definition = f"Testus syntheticus strain LOCUS-1 contig_{ci}, whole genome shotgun sequence"
        write_record(out, name, name, definition, seq, feats, circ)
    with open(a.output, "w") as fh:
        fh.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
