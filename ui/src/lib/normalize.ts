// Between-sample normalisation, in plain TypeScript so that the tests can load it alone.

/** Size factors by the median of ratios (DESeq2). */
export function medianRatioFactors(counts: number[][]): number[] {
  const n = counts[0]?.length ?? 0;
  const logs: number[][] = counts.map(() => []);
  for (let i = 0; i < n; i++) {
    if (counts.some((c) => c[i] === 0)) continue;
    const lg = counts.map((c) => Math.log(c[i]));
    const mean = lg.reduce((a, b) => a + b, 0) / lg.length;
    lg.forEach((v, j) => logs[j].push(v - mean));
  }
  if (logs.some((v) => !v.length)) {
    const tot = counts.map((c) => c.reduce((a, b) => a + b, 0) || 1);
    const g = Math.exp(tot.reduce((a, t) => a + Math.log(t), 0) / tot.length);
    return tot.map((t) => t / g);
  }
  return logs.map((v) => {
    v.sort((a, b) => a - b);
    const k = v.length >> 1;
    return Math.exp(v.length % 2 ? v[k] : (v[k - 1] + v[k]) / 2);
  });
}

/** TMM normalisation factors (Robinson and Oshlack 2010, the edgeR defaults). */
export function tmmFactors(counts: number[][]): number[] {
  const keep = (counts[0] ?? []).map((_, i) => i).filter((i) => counts.some((c) => c[i] > 0));
  const x = counts.map((c) => keep.map((i) => c[i]));
  const lib = x.map((c) => c.reduce((a, b) => a + b, 0) || 1);
  if (x.length < 2 || !keep.length) return x.map(() => 1);
  const q75 = x.map((c, j) => {
    const s = [...c].sort((a, b) => a - b);
    const h = (s.length - 1) * 0.75, k = Math.floor(h);
    return (s[k] + (h - k) * ((s[k + 1] ?? s[k]) - s[k])) / lib[j];
  });
  const avg = q75.reduce((a, b) => a + b, 0) / q75.length;
  let ref = 0;
  q75.forEach((v, j) => { if (Math.abs(v - avg) < Math.abs(q75[ref] - avg)) ref = j; });
  const ranks = (v: number[]) => {
    const o = v.map((_, i) => i).sort((a, b) => v[a] - v[b]);
    const r = new Array<number>(v.length);
    for (let i = 0; i < o.length; ) {
      let e = i;
      while (e + 1 < o.length && v[o[e + 1]] === v[o[i]]) e++;
      for (let k = i; k <= e; k++) r[o[k]] = (i + e) / 2 + 1;
      i = e + 1;
    }
    return r;
  };
  const f = x.map((c, j) => {
    const M: number[] = [], A: number[] = [], W: number[] = [];
    c.forEach((o, i) => {
      const r = x[ref][i];
      if (!o || !r) return;
      M.push(Math.log2(o / lib[j] / (r / lib[ref])));
      A.push((Math.log2(o / lib[j]) + Math.log2(r / lib[ref])) / 2);
      W.push((lib[j] - o) / lib[j] / o + (lib[ref] - r) / lib[ref] / r);
    });
    if (!M.length || Math.max(...M.map(Math.abs)) < 1e-6) return 1;
    const n = M.length, loL = Math.floor(n * 0.3) + 1, loS = Math.floor(n * 0.05) + 1;
    const rm = ranks(M), ra = ranks(A);
    let num = 0, den = 0;
    for (let i = 0; i < n; i++)
      if (rm[i] >= loL && rm[i] <= n + 1 - loL && ra[i] >= loS && ra[i] <= n + 1 - loS) {
        num += M[i] / W[i];
        den += 1 / W[i];
      }
    return den ? 2 ** (num / den) : 1;
  });
  const g = Math.exp(f.reduce((a, v) => a + Math.log(v), 0) / f.length);
  return f.map((v) => v / g);
}
