// Translation helpers used to draw the six reading frames.

export interface GeneticCode {
  id: number;
  name: string;
  aas: string;
  starts: string[];
}

export const CODES: GeneticCode[] = [
  { id: 11, name: 'Bacteria, archaea, plastids (11)', aas: 'FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG', starts: ['TTG', 'CTG', 'ATT', 'ATC', 'ATA', 'ATG', 'GTG'] },
  { id: 1, name: 'Standard (1)', aas: 'FFLLSSSSYY**CC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG', starts: ['TTG', 'CTG', 'ATG'] },
  { id: 4, name: 'Mycoplasma, mould mitochondria (4)', aas: 'FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG', starts: ['TTA', 'TTG', 'CTG', 'ATT', 'ATC', 'ATA', 'ATG', 'GTG'] },
  { id: 2, name: 'Vertebrate mitochondria (2)', aas: 'FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIMMTTTTNNKKSS**VVVVAAAADDEEGGGG', starts: ['ATT', 'ATC', 'ATA', 'ATG', 'GTG'] },
  { id: 3, name: 'Yeast mitochondria (3)', aas: 'FFLLSSSSYY**CCWWTTTTPPPPHHQQRRRRIIMMTTTTNNKKSSRRVVVVAAAADDEEGGGG', starts: ['ATA', 'ATG'] },
  { id: 5, name: 'Invertebrate mitochondria (5)', aas: 'FFLLSSSSYY**CCWWLLLLPPPPHHQQRRRRIIMMTTTTNNKKSSSSVVVVAAAADDEEGGGG', starts: ['TTG', 'ATT', 'ATC', 'ATA', 'ATG', 'GTG'] },
  { id: 6, name: 'Ciliates (6)', aas: 'FFLLSSSSYYQQCC*WLLLLPPPPHHQQRRRRIIIMTTTTNNKKSSRRVVVVAAAADDEEGGGG', starts: ['ATG'] },
];

export function codeById(id: number): GeneticCode {
  return CODES.find((c) => c.id === id) ?? CODES[0];
}

const IDX: Record<string, number> = { T: 0, U: 0, C: 1, A: 2, G: 3 };
const COMP: Record<string, string> = { A: 'T', T: 'A', G: 'C', C: 'G', U: 'A', N: 'N' };

export function complement(b: string): string {
  return COMP[b] ?? 'N';
}

export function codonAA(c0: string, c1: string, c2: string, code: GeneticCode): string {
  const a = IDX[c0], b = IDX[c1], d = IDX[c2];
  if (a === undefined || b === undefined || d === undefined) return 'X';
  return code.aas[a * 16 + b * 4 + d];
}

/** Index of the frame (0-2 forward, 3-5 reverse) of a codon at `pos`. */
export function forwardFrame(pos: number): number {
  return pos % 3;
}
export function reverseFrame(pos: number, recordLength: number): number {
  return 3 + ((((recordLength - (pos + 3)) % 3) + 3) % 3);
}

export interface FrameMarks {
  /** codon start positions (0-based, leftmost base) of stop codons per frame */
  stops: number[][];
  /** ATG start codons per frame */
  starts: number[][];
}

/**
 * Stop and ATG codons of the six frames inside `seq`, which starts at genome
 * position `offset`. Forward frame f holds codons where pos % 3 === f;
 * reverse frames are counted from the end of the record, as in Artemis.
 */
export function frameMarks(seq: string, offset: number, recordLength: number, code: GeneticCode): FrameMarks {
  const stops: number[][] = [[], [], [], [], [], []];
  const starts: number[][] = [[], [], [], [], [], []];
  for (let i = 0; i + 3 <= seq.length; i++) {
    const pos = offset + i;
    const c0 = seq[i], c1 = seq[i + 1], c2 = seq[i + 2];
    const f = codonAA(c0, c1, c2, code);
    if (f === '*') stops[pos % 3].push(pos);
    else if (c0 === 'A' && c1 === 'T' && c2 === 'G') starts[pos % 3].push(pos);
    const r = codonAA(complement(c2), complement(c1), complement(c0), code);
    if (r === '*') stops[reverseFrame(pos, recordLength)].push(pos);
    else if (c0 === 'C' && c1 === 'A' && c2 === 'T') starts[reverseFrame(pos, recordLength)].push(pos);
  }
  return { stops, starts };
}

/** Amino acid of the codon at `pos` on the forward or reverse strand. */
export function aaAt(seq: string, offset: number, pos: number, reverse: boolean, code: GeneticCode): string {
  const i = pos - offset;
  if (i < 0 || i + 3 > seq.length) return '';
  const c0 = seq[i], c1 = seq[i + 1], c2 = seq[i + 2];
  return reverse ? codonAA(complement(c2), complement(c1), complement(c0), code) : codonAA(c0, c1, c2, code);
}

/** Reading-frame index (0-2 forward, 3-5 reverse) of each span of a CDS. */
export function cdsFrames(
  spans: [number, number, number][],
  codonStart: number,
  recordLength: number,
): { s: number; e: number; frame: number }[] {
  const out: { s: number; e: number; frame: number }[] = [];
  let acc = -(codonStart - 1);
  for (const [s, e, st] of spans) {
    const skip = (((-acc) % 3) + 3) % 3;
    if (st >= 0) out.push({ s, e, frame: forwardFrame(s + skip) });
    else out.push({ s, e, frame: reverseFrame(e - skip - 3, recordLength) });
    acc += e - s;
  }
  return out;
}
