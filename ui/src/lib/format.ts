const nf = new Intl.NumberFormat('en-US');

/** 1234567 → "1,234,567" */
export function num(n: number): string {
  return nf.format(Math.round(n));
}

/** Compact length: 950 bp, 12.4 kb, 4.64 Mb */
export function bp(n: number): string {
  if (n < 1000) return `${Math.round(n)} bp`;
  if (n < 1e6) return `${trim(n / 1e3)} kb`;
  return `${trim(n / 1e6)} Mb`;
}

function trim(x: number): string {
  const digits = x >= 100 ? 0 : x >= 10 ? 1 : 2;
  return x.toLocaleString('en-US', { maximumFractionDigits: digits });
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

/** Number with up to `d` decimals, en-US. */
export function dec(v: number, d = 2): string {
  return v.toLocaleString('en-US', { maximumFractionDigits: d });
}

/** Fold change in words from a log2 fold change. */
export function foldWords(lfc: number, cond: string): string {
  if (!isFinite(lfc)) return '';
  const f = Math.pow(2, Math.abs(lfc));
  if (Math.abs(lfc) < 0.1) return 'about the same';
  return `about ${f >= 10 ? Math.round(f) : f.toLocaleString('en-US', { maximumFractionDigits: 1 })}× ${lfc > 0 ? 'higher' : 'lower'} in ${cond}`;
}
