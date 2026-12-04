const nf = new Intl.NumberFormat('it-IT');

/** 1234567 → "1.234.567" */
export function num(n: number): string {
  return nf.format(Math.round(n));
}

/** Compact length: 950 bp, 12,4 kb, 4,64 Mb */
export function bp(n: number): string {
  if (n < 1000) return `${Math.round(n)} bp`;
  if (n < 1e6) return `${trim(n / 1e3)} kb`;
  return `${trim(n / 1e6)} Mb`;
}

function trim(x: number): string {
  const digits = x >= 100 ? 0 : x >= 10 ? 1 : 2;
  return x.toLocaleString('it-IT', { maximumFractionDigits: digits });
}

/** Ruler label for a 1-based position, with unit chosen by tick step. */
export function tickLabel(pos: number, step: number): string {
  if (step >= 1e6) return `${trim(pos / 1e6)} Mb`;
  if (step >= 1e3) return `${trim(pos / 1e3)} kb`;
  return num(pos);
}

export function strandSymbol(s: number): string {
  return s > 0 ? '+' : s < 0 ? '−' : '·';
}

/** Location shown to people: 1-based inclusive. */
export function range(record: string, start: number, end: number): string {
  return `${record}:${num(start + 1)}-${num(end)}`;
}

/** Split a sequence into lines of `width` characters. */
export function wrap(seq: string, width = 60): string {
  const out: string[] = [];
  for (let i = 0; i < seq.length; i += width) out.push(seq.slice(i, i + width));
  return out.join('\n');
}
