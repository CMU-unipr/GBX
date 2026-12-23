// PDF reports: the RNA-seq analysis, the sheet of one gene, and primers.
import { refLines } from './references';
import { app, notify } from './store.svelte';
import { call } from './api';
import { saveBinary, slug } from './figure';
import { num, dec } from './format';
import type { FeatureDetail, FeatureLite } from './types';
import { rna, conditions, conditionColor, correlations, currentAll, currentDe, libIndex, libraryOf, logNormalized, normalizedAll, pca, UNIT_LABEL, type DeData } from './samples.svelte';
import { crit, designs, dgText, MODES, place, primerSettings, type Check, type Pair, type Primer, type Product, type Structure } from './primers.svelte';
import { domainKey, domains } from './online.svelte';
import { kindStyle } from './colors';
import { BLUE, INK, LINE, MUTED, RED, ticks, Pdf, type Cell, type Frame } from './pdf';

declare const __APP_VERSION__: string;
const GREY = '#b9c1cb';
const today = () => new Date().toLocaleDateString('en-GB', { day: 'numeric', month: 'long', year: 'numeric' });
const fp = (p: number | null | undefined) => (p === null || p === undefined ? '—' : p === 0 ? '< 1e-300' : p < 0.001 ? p.toExponential(1) : dec(p, 3));
const f2 = (v: number) => v.toFixed(2);
const mean1 = (v: number) => (v >= 100 ? num(Math.round(v)) : dec(v, 1));

async function start(title: string, sub: string): Promise<Pdf> {
  const p = await Pdf.create(title, `GBX ${__APP_VERSION__} · ${app.genome?.name ?? ''} · ${title}`);
  p.title(title, sub);
  return p;
}
async function finish(p: Pdf, name: string) {
  if (await saveBinary(`${slug(name)}.pdf`, p.bytes(), 'pdf', 'PDF document')) notify('PDF saved');
}
async function guard(f: () => Promise<void>) {
  try {
    await f();
  } catch (e) {
    notify(`Cannot write the PDF: ${e instanceof Error ? e.message : e}`, 'error', 8000);
  }
}

// ---------- RNA-seq ----------

interface G { id: number; label: string; name: string; product: string; base: number; lfc: number; shr: number | null; padj: number | null; p: number | null }
const geneName = (g: { label: string; name: string }) => (g.name && g.name !== g.label ? g.name : g.label);

function genesOf(d: DeData): G[] {
  const c = rna.counts!;
  return d.featureIds.map((id, i) => {
    const f = c.features[c.row.get(id) ?? -1], g = d.genes[i];
    return { id, label: f?.label ?? String(id), name: f?.name ?? '', product: f?.product ?? '', base: g.baseMean, lfc: g.log2fc, shr: g.shrunkLfc ?? null, padj: g.padj, p: g.pvalue };
  });
}

function scatter(f: Frame, list: G[], d: DeData, kind: 'ma' | 'volcano') {
  const v = list.filter((g) => g.base > 0 && isFinite(g.lfc));
  const lim = Math.min(10, Math.max(2, ...v.map((g) => Math.abs(g.lfc)))) * 1.05;
  const sig = (g: G) => g.padj !== null && g.padj < d.fdr;
  const yv = (g: G) => (g.padj ? -Math.log10(g.padj) : g.padj === 0 ? 300 : 0);
  const cl = (x: number) => Math.max(-lim, Math.min(lim, x));
  const top = Math.max(3, Math.min(60, Math.max(...v.map((g) => (g.padj === 0 ? 0 : yv(g)))) * 1.08));
  let xy: (g: G) => [number, number];
  if (kind === 'ma') {
    const lx = v.map((g) => Math.log10(g.base)), a = Math.floor(Math.min(...lx)), b = Math.ceil(Math.max(...lx));
    f.range(a, b, -lim, lim);
    for (const t of [-1, 0, 1]) f.line(f.x(a), f.y(t), f.x(b), f.y(t), t ? GREY : MUTED, 0.5, t ? [2, 2] : []);
    f.axes(Array.from({ length: b - a + 1 }, (_, i) => ({ v: a + i, t: num(10 ** (a + i)) })), ticks(-lim, lim), 'mean normalised count', `log2 fold change, ${d.b} / ${d.a}`);
    xy = (g) => [f.x(Math.log10(g.base)), f.y(cl(g.lfc))];
  } else {
    f.range(-lim, lim, 0, top);
    f.line(f.x(-lim), f.y(-Math.log10(d.fdr)), f.x(lim), f.y(-Math.log10(d.fdr)), GREY, 0.5, [2, 2]);
    for (const t of [-1, 1]) f.line(f.x(t), f.y(0), f.x(t), f.y(top), GREY, 0.5, [2, 2]);
    f.axes(ticks(-lim, lim), ticks(0, top), `log2 fold change, ${d.b} / ${d.a}`, '−log10 adjusted p-value');
    xy = (g) => [f.x(cl(g.lfc)), f.y(Math.min(yv(g), top))];
  }
  for (const s of [false, true]) for (const g of v) if (sig(g) === s) f.dot(...xy(g), s ? 1.5 : 1, s ? (g.lfc > 0 ? RED : BLUE) : GREY);
  const used: [number, number, number][] = [];
  for (const g of v.filter(sig).sort((a, b) => (a.padj ?? 1) - (b.padj ?? 1)).slice(0, 25)) {
    const [x, y] = xy(g), t = geneName(g), w = t.length * 3.4 + 4, end = x + w > f.ox + f.w, x0 = end ? x - w : x;
    if (used.length >= 10 || used.some(([a, b, c]) => Math.abs(b - y) < 7 && x0 < a + c && x0 + w > a)) continue;
    used.push([x0, y, w]);
    f.text(t, end ? x - 3 : x + 3, y + 2, { size: 6, align: end ? 'right' : 'left' });
  }
}

function pcaPlot(f: Frame) {
  const p = pca();
  if (!p) return f.text('At least three samples are needed', f.ox + 20, f.oy + 40, { color: MUTED });
  const ext = (v: number[]) => { const a = Math.min(...v), b = Math.max(...v), k = (b - a || 1) * 0.18; return [a - k, b + k]; };
  const [a, b] = ext(p.pc1), [c, d] = ext(p.pc2);
  f.range(a, b, c, d);
  f.axes(ticks(a, b), ticks(c, d), `PC1 (${dec(p.var1 * 100, 0)}% of the variance)`, `PC2 (${dec(p.var2 * 100, 0)}%)`);
  p.names.forEach((n, i) => {
    const x = f.x(p.pc1[i]), right = x > f.ox + f.w * 0.72;
    f.dot(x, f.y(p.pc2[i]), 3, conditionColor(p.conds[i]));
    f.text(n, x + (right ? -5 : 5), f.y(p.pc2[i]) + 2.3, { size: 6.5, align: right ? 'right' : 'left' });
  });
}

function heat(f: Frame, rows: string[], cols: { name: string; color: string }[], v: number[][], color: (x: number) => string, show?: (x: number) => string) {
  const lw = Math.min(90, Math.max(...rows.map((r) => r.length)) * 3.7 + 6), top = 34;
  const cw = (f.w - lw) / cols.length, rh = (f.h - top) / rows.length;
  cols.forEach((c, j) => {
    f.rect(f.ox + lw + j * cw, f.oy + top - 6, cw - 1, 4, c.color);
    const n = Math.max(3, Math.floor(cw / 3.2));
    f.text(c.name.length > n ? c.name.slice(0, n - 1) + '…' : c.name, f.ox + lw + j * cw + cw / 2, f.oy + top - 10, { size: 6, align: 'center' });
  });
  rows.forEach((r, i) => {
    if (rh > 5) f.text(r, f.ox + lw - 4, f.oy + top + i * rh + rh / 2 + 2, { size: 6, align: 'right' });
    v[i].forEach((x, j) => {
      f.rect(f.ox + lw + j * cw, f.oy + top + i * rh, cw - 0.6, rh - 0.4, color(x));
      if (show && cw > 16 && rh > 8) f.text(show(x), f.ox + lw + j * cw + cw / 2, f.oy + top + i * rh + rh / 2 + 2, { size: 6, align: 'center' });
    });
  });
}
const mix = (a: number[], b: number[], t: number) => '#' + a.map((x, i) => Math.round(x + (b[i] - x) * t).toString(16).padStart(2, '0')).join('');
const zColor = (z: number) => { const t = Math.max(-1, Math.min(1, z / 2)); return t >= 0 ? mix([255, 255, 255], [214, 75, 58], t) : mix([255, 255, 255], [47, 115, 192], -t); };

function geneTable(p: Pdf, list: G[]) {
  p.table(
    [{ title: 'Gene', w: 17 }, { title: 'Product', w: 42 }, { title: 'Mean', w: 9, right: true }, { title: 'log2FC', w: 9, right: true }, { title: 'shrunken', w: 10, right: true }, { title: 'padj', w: 10, right: true }],
    list.map((g): Cell[] => [{ t: g.name && g.name !== g.label ? `${g.name} (${g.label})` : g.label, bold: true }, g.product || '—', mean1(g.base), { t: f2(g.lfc), color: g.lfc > 0 ? RED : BLUE }, g.shr === null ? '—' : f2(g.shr), fp(g.padj)]),
    7.5,
  );
}

export const exportRnaReport = () => guard(async () => {
  const d = currentDe(), c = rna.counts;
  if (!d || !c) return notify('Run a comparison first', 'error');
  const g = app.genome!;
  const p = await start('RNA-seq report', `${g.name} · ${today()} · GBX ${__APP_VERSION__}`);
  const list = genesOf(d), sig = list.filter((x) => x.padj !== null && x.padj < d.fdr);
  const up = sig.filter((x) => x.lfc > 0), down = sig.filter((x) => x.lfc < 0);
  const byP = (a: G, b: G) => (a.padj ?? 2) - (b.padj ?? 2) || Math.abs(b.lfc) - Math.abs(a.lfc);

  p.h('Summary');
  if (!d.tested) p.p(`${d.b} against ${d.a}: fold changes only, without a statistical test. ${d.note}`);
  else if (d.test === 'any') p.p(`${num(sig.length)} genes differ among the ${d.others.length + 2} conditions (${[d.a, d.b, ...d.others].join(', ')}) with an adjusted p-value below ${d.fdr}.`, { bold: true, size: 10.5 });
  else p.p(`${num(up.length)} genes are higher and ${num(down.length)} are lower in ${d.b} than in ${d.a} (adjusted p-value below ${d.fdr}${d.lfcThreshold ? `, change larger than ${dec(2 ** d.lfcThreshold, 1)}-fold` : ''}).`, { bold: true, size: 10.5 });
  if (d.tested) p.p(`${num(list.filter((x) => x.padj !== null).length)} genes have an adjusted p-value; ${num(up.filter((x) => x.lfc >= 1).length)} of the higher and ${num(down.filter((x) => x.lfc <= -1).length)} of the lower genes change at least two-fold.${d.outliers ? ` ${d.outliers} genes were not tested because one sample has an extreme count.` : ''}`);
  if (d.tested && (d.nA < 3 || d.nB < 3)) p.p(`Caution: ${d.nB} and ${d.nA} samples are few. Three or more biological replicates per condition are recommended.`, { color: RED });

  p.h('Samples');
  const done = rna.samples.filter((s) => s.result && c.samples.some((x) => x.id === s.id));
  const sf = new Map(d.sizeFactors.map((f) => [f.sampleId, f.factor]));
  p.table(
    [{ title: 'Sample', w: 20 }, { title: 'Condition', w: 15 }, ...(rna.useBatch ? [{ title: 'Batch', w: 9 }] : []), { title: 'Reads or pairs', w: 14, right: true }, { title: 'On genes', w: 10, right: true }, { title: 'rRNA', w: 8, right: true }, { title: 'Library', w: 13 }, { title: 'Size factor', w: 10, right: true }],
    done.map((s) => {
      const r = s.result!, st = r.stats[libIndex(libraryOf(s))], rr = r.byKind.find(([k]) => k === 'rRNA')?.[1] ?? 0;
      return [{ t: s.name, bold: true }, { t: s.condition, color: conditionColor(s.condition) }, ...(rna.useBatch ? [s.batch || '—'] : []), num(r.fragments), `${((100 * st.assigned) / Math.max(1, r.fragments)).toFixed(1)}%`, `${((100 * rr) / Math.max(1, st.assigned)).toFixed(1)}%`, libraryOf(s), sf.has(s.id) ? dec(sf.get(s.id)!, 3) : '—'];
    }),
  );

  p.h('Do the replicates agree?', 270);
  const cor = correlations();
  p.figures(200, [
    { caption: `Principal component analysis of the ${num(Math.min(500, pca()?.genes ?? 500))} most variable genes (log2 normalised counts). Replicates should lie close to each other.`, draw: pcaPlot },
    { caption: 'Pearson correlation between samples (log2 normalised counts). Darker is more similar.', draw: (f) => { if (cor) { const lo = Math.min(0.9, ...cor.r.flat().filter(Number.isFinite)); heat(f, cor.names, cor.names.map((n, i) => ({ name: n, color: conditionColor(cor.conds[i]) })), cor.r, (x) => (Number.isFinite(x) ? mix([255, 255, 255], [90, 170, 168], (x - lo) / (1 - lo || 1)) : '#eeeeee'), (x) => (Number.isFinite(x) ? x.toFixed(3) : 'n/a')); } } },
  ]);

  p.h(d.test === 'any' ? `Any difference among the conditions` : `${d.b} against ${d.a}`, 295);
  p.figures(225, [
    ...(d.tested ? [{ caption: `Volcano plot. Red: higher in ${d.b}; blue: lower. Dashed: adjusted p-value ${d.fdr} and two-fold change.`, draw: (f: Frame) => scatter(f, list, d, 'volcano') }] : []),
    { caption: `MA plot: fold change against mean expression. Dashed: two-fold change.`, draw: (f: Frame) => scatter(f, list, d, 'ma') },
  ]);
  const ranked = d.tested ? [...sig].sort(byP) : [...list].filter((x) => x.base > 10).sort((a, b) => Math.abs(b.lfc) - Math.abs(a.lfc));
  const N = 30;
  for (const [t, l] of [[`Higher in ${d.b}`, ranked.filter((x) => x.lfc > 0)], [`Lower in ${d.b}`, ranked.filter((x) => x.lfc < 0)]] as const) {
    p.h2(`${t}: ${l.length > N && d.tested ? `the ${N} most significant of ${num(l.length)}` : d.tested ? num(l.length) : `the ${Math.min(N, l.length)} largest changes`}`);
    if (l.length) geneTable(p, l.slice(0, N));
    else p.p('None.');
  }

  const ln = logNormalized();
  if (ln && ranked.length > 1) {
    const order = [d.a, d.b, ...(d.test === 'any' ? d.others : [])];
    const js = ln.conds.map((x, j) => ({ x, j })).filter((x) => order.includes(x.x)).sort((a, b) => order.indexOf(a.x) - order.indexOf(b.x));
    const rows = ranked.slice(0, 40);
    const z = rows.map((r) => { const v = js.map((k) => ln.m[k.j][c.row.get(r.id)!]), m = v.reduce((a, b) => a + b, 0) / v.length, s = Math.sqrt(v.reduce((a, b) => a + (b - m) ** 2, 0) / Math.max(1, v.length - 1)) || 1; return v.map((x) => (x - m) / s); });
    p.figures(Math.min(430, 40 + rows.length * 10), [{ caption: `The ${rows.length} ${d.tested ? 'most significant genes' : 'largest changes'}. Colour: z-score of the log2 normalised counts of each gene (blue lower, red higher than the mean of the gene).`, draw: (f) => heat(f, rows.map(geneName), js.map((k) => ({ name: ln.names[k.j], color: conditionColor(k.x) })), z, zColor) }]);
  }

  if (d.tested) {
    p.h('Is the statistical model appropriate?', 240);
    p.figures(170, [
      { caption: 'Distribution of the p-values of genes with a mean above 1. Expected: flat, with a peak near 0 when genes change.', draw: (f) => {
        const h = new Array<number>(20).fill(0);
        for (const x of list) if (x.p !== null && x.base > 1) h[Math.min(19, Math.floor(x.p * 20))]++;
        f.range(0, 1, 0, Math.max(1, ...h) * 1.05);
        h.forEach((n, i) => f.rect(f.x(i / 20), f.y(n), f.x((i + 1) / 20) - f.x(i / 20) - 0.6, f.y(0) - f.y(n), '#7fb5b4'));
        f.axes(ticks(0, 1), ticks(0, Math.max(1, ...h), 4), 'p-value', 'genes');
      } },
      { caption: 'Variability (dispersion) of each gene after shrinkage and, in red, the trend shared by all the genes.', draw: (f) => {
        const v = d.genes.filter((x) => x.baseMean > 0 && x.dispersion && x.dispTrend).map((x) => [Math.log10(x.baseMean), Math.log10(Math.max(1e-4, x.dispersion!)), Math.log10(x.dispTrend!)]);
        if (!v.length) return;
        const a = Math.floor(Math.min(...v.map((x) => x[0]))), b = Math.ceil(Math.max(...v.map((x) => x[0])));
        const top = Math.max(1, Math.ceil(Math.max(...v.map((x) => x[1]))));
        f.range(a, b, -4, top);
        for (const x of v) f.dot(f.x(x[0]), f.y(x[1]), 0.8, GREY);
        const s = v.sort((x, y) => x[0] - y[0]);
        const inside = (t: number) => Math.min(top, Math.max(-4, t));
        for (let i = 1; i < s.length; i++) f.line(f.x(s[i - 1][0]), f.y(inside(s[i - 1][2])), f.x(s[i][0]), f.y(inside(s[i][2])), RED, 1);
        f.axes(Array.from({ length: b - a + 1 }, (_, i) => ({ v: a + i, t: num(10 ** (a + i)) })), Array.from({ length: top + 5 }, (_, i) => ({ v: i - 4, t: String(+(10 ** (i - 4)).toPrecision(1)) })), 'mean normalised count', 'dispersion');
      } },
    ]);
  }

  const all = currentAll();
  if (all && all.items.length > 1) {
    p.h('All the comparisons');
    p.table([{ title: 'Comparison', w: 40 }, { title: 'Samples', w: 14 }, { title: 'Higher', w: 12, right: true }, { title: 'Lower', w: 12, right: true }], all.items.map((x) => [`${x.b} against ${x.a}`, `${x.nB} vs ${x.nA}`, { t: num(x.genes.filter((y) => y.padj !== null && y.padj < x.fdr && y.log2fc > 0).length), color: RED }, { t: num(x.genes.filter((y) => y.padj !== null && y.padj < x.fdr && y.log2fc < 0).length), color: BLUE }]));
  }

  p.h('Methods');
  const lib = [...new Set(done.map((s) => libraryOf(s)))].join(', ');
  p.p(`Reads were assigned to genes by GBX ${__APP_VERSION__} with the rules of featureCounts: a read or read pair counts once when it overlaps exactly one gene (library: ${lib}; minimum mapping quality ${rna.minMapq}; multi-mapping reads ${rna.countMultimapping ? 'counted' : 'not counted'}). Counts of ${done.length} samples were normalised with size factors (median of ratios).`);
  if (d.tested) {
    p.p(`Test: ${d.method}. Model: ~ ${d.batch ? 'batch + ' : ''}condition, ${d.residualDf} residual degrees of freedom.${d.others.length ? ` The samples of ${d.others.join(', ')} were included to estimate the variability.` : ''} P-values were adjusted with the Benjamini–Hochberg procedure after independent filtering (mean normalised count of at least ${dec(d.filterThreshold, 2)}); target false discovery rate ${d.fdr * 100}%. Genes with an extreme count in one sample (Cook's distance) have no p-value. "Shrunken" fold changes are corrected towards zero when a gene has little information.${d.note ? ` ${d.note}` : ''}`);
    p.p('References: Liao Y et al. (2014) Bioinformatics 30:923–930. Love MI, Huber W, Anders S (2014) Genome Biology 15:550. Benjamini Y, Hochberg Y (1995) J R Stat Soc B 57:289–300. Zhu A, Ibrahim JG, Love MI (2019) Bioinformatics 35:2084–2092.', { size: 8, color: MUTED });
  }
  p.h('References');
  for (const r of refLines('liao2014', 'love2014', 'anders2010', 'robinson2010', 'zhu2019', 'benjamini1995')) p.p(r, { size: 8, color: MUTED });
  await finish(p, `${g.name}_RNAseq_${d.b}_vs_${d.a}`);
});

// ---------- primers ----------

function criteria(p: Pdf) {
  const s = primerSettings();
  p.h('Criteria and methods');
  p.p(`Purpose: ${MODES.find((m) => m.id === crit.mode)?.label}. ${crit.mode === 'whole' ? `Primers within ${s.flank} bp outside the gene` : `Product ${s.productMin}–${s.productMax} bp`}; primers of ${s.minLen}–${s.maxLen} nt, Tm ${s.minTm}–${s.maxTm} °C, GC ${s.minGc}–${s.maxGc}%${s.gcClamp ? ', one to three G or C among the last five bases' : ''}, no hairpin or dimer with a Tm above 47 °C.`);
  p.p(`Melting temperatures: nearest-neighbour model (SantaLucia 1998) with ${s.naMm} mM Na⁺/K⁺, ${s.mgMm} mM Mg²⁺, ${s.dntpMm} mM dNTP and ${s.oligoNm} nM primer. ΔG at 37 °C (SantaLucia and Hicks 2004). Specificity: all the positions of the open genome, on both strands; a site is considered when it has up to 5 mismatches and at most one in the last five bases at the 3′ end.`);
  p.p('Annealing: the value given (lower Tm minus 3 °C) is a starting point for Taq; test a gradient and follow the maker of the polymerase. Confirm qPCR primers with a melting curve and a standard curve (efficiency 90–110%).');
  p.p('References: SantaLucia J (1998) PNAS 95:1460–1465. SantaLucia J, Hicks D (2004) Annu Rev Biophys Biomol Struct 33:415–440. Rychlik W et al. (1990) Nucleic Acids Res 18:6409–6412.', { size: 8, color: MUTED });
}
function oligoTable(p: Pdf, o: { n: string; p: Primer }[]) {
  p.table(
    [{ title: 'Oligo', w: 11 }, { title: 'Sequence 5′→3′', w: 40, mono: true }, { title: 'nt', w: 5, right: true }, { title: 'Tm °C', w: 7, right: true }, { title: 'GC', w: 6, right: true }, { title: 'Hairpin', w: 17 }, { title: 'Self-dimer', w: 17 }, { title: 'Sites', w: 6, right: true }],
    o.map((x) => [{ t: x.n, bold: true }, x.p.seq, String(x.p.seq.length), x.p.tm.toFixed(1), `${Math.round(x.p.gc)}%`, dgText(x.p.hairpin), dgText(x.p.selfDimer), String(x.p.sites)]), 7.5);
}
function structures(p: Pdf, list: { t: string; s: Structure }[]) {
  for (const x of list.filter((x) => x.s.tm !== null && x.s.dg <= -2)) {
    p.room(50);
    p.p(`${x.t}: ${dgText(x.s)}${x.s.end3 ? ' (includes a 3′ end)' : ''}`, { size: 8 });
    p.mono(x.s.drawing);
  }
}
function productTable(p: Pdf, l: Product[]) {
  p.table([{ title: 'Product', w: 15 }, { title: 'Position', w: 36 }, { title: 'bp', w: 8, right: true }, { title: 'Gene', w: 25 }, { title: 'Mismatches', w: 14 }], l.slice(0, 20).map((x, i) => [`${i + 1}${x.intended ? ' (expected)' : ''}`, place(x), num(x.size), x.gene || '—', `${x.ends[0]} ${x.mismatches[0]}, ${x.ends[1]} ${x.mismatches[1]}`]), 7.5);
  if (l.length > 20) p.p(`and ${l.length - 20} more products.`, { size: 8 });
}
/** the amplicon with the primers and the probe marked */
function ampliconBlock(p: Pdf, x: Pair) {
  const n = 80, cw = 5.4;
  const zone = (i: number) => (i < x.left.seq.length ? '#ffe2a8' : i >= x.amplicon.length - x.right.seq.length ? '#bfe3d0' : x.probe && i >= x.probe.start - x.left.start && i < x.probe.end - x.left.start ? '#d9cdf2' : '');
  for (let i = 0; i < x.amplicon.length; i += n) {
    p.room(12);
    const s = x.amplicon.slice(i, i + n);
    [...s].forEach((_, k) => { const c = zone(i + k); if (c) p.d.setFillColor(c).rect(p.L + 34 + k * cw, p.y + 1, cw + 0.2, 10, 'F'); });
    p.font(7, false, MUTED);
    p.d.text(String(i + 1), p.L + 28, p.y + 9, { align: 'right' });
    p.font(8, false, INK, true);
    [...s].forEach((b, k) => p.d.text(b, p.L + 34 + k * cw + 0.3, p.y + 9));
    p.y += 12;
  }
  p.p(`Yellow: forward primer. Green: reverse primer (its complement is shown).${x.probe ? ' Violet: probe.' : ''}`, { size: 7.5, color: MUTED });
}

function pairBlock(p: Pdf, x: Pair, full: boolean) {
  const o = [{ n: 'Forward', p: x.left }, ...(x.probe ? [{ n: 'Probe', p: x.probe }] : []), { n: 'Reverse', p: x.right }];
  oligoTable(p, o);
  p.p(`Product ${num(x.product)} bp, GC ${Math.round(x.productGc)}%, Tm ${x.productTm.toFixed(1)} °C. Anneal at ${x.annealing} °C to start, gradient ${x.annealing - 3}–${x.annealing + 5} °C (calculated optimum ${x.annealingOpt.toFixed(1)} °C). Dimer between the primers: ${dgText(x.dimer)}. ${x.amplicons === 1 ? 'One product expected on the genome.' : `${x.amplicons} products possible on the genome.`}`);
  for (const w of x.warnings) p.p(w, { color: RED, size: 8.5 });
  if (full || x.products.length > 1) productTable(p, x.products);
  if (!full) return;
  if (x.amplicon.length <= 3000) { p.h2('Sequence of the product'); ampliconBlock(p, x); }
  const s = [...o.flatMap((k) => [{ t: `${k.n}, hairpin`, s: k.p.hairpin }, { t: `${k.n}, self-dimer`, s: k.p.selfDimer }]), { t: 'Forward with reverse', s: x.dimer }];
  if (s.some((k) => k.s.tm !== null && k.s.dg <= -2)) { p.h2('Structures with ΔG of −2 kcal/mol or stronger'); structures(p, s); }
}

export interface PrimerRow { label: string; gene: string; product: string; pairs: Pair[]; error: string | null }
export const exportPrimerReport = (rows: PrimerRow[]) => guard(async () => {
  const one = rows.length === 1, g = app.genome!;
  const p = await start(one ? `Primers for ${rows[0].label}` : `Primers for ${num(rows.length)} genes`, `${g.name} · ${today()} · GBX ${__APP_VERSION__}`);
  p.h('Oligos to order');
  const many = one && rows[0].pairs.length > 1;
  p.table([{ title: 'Name', w: 30 }, { title: 'Sequence 5′→3′', w: 50, mono: true }, { title: 'Tm °C', w: 9, right: true }, { title: 'Product', w: 11, right: true }], rows.flatMap((r) => r.pairs.flatMap((x, i) => {
    const s = many ? String(i + 1) : '';
    return [{ n: 'F', p: x.left }, ...(x.probe ? [{ n: 'P', p: x.probe }] : []), { n: 'R', p: x.right }].map((o): Cell[] => [{ t: `${r.label}_${o.n}${s}`, bold: true }, o.p.seq, o.p.tm.toFixed(1), `${num(x.product)} bp`]);
  })));
  const bad = rows.filter((r) => !r.pairs.length);
  if (bad.length) p.p(`Without a pair: ${bad.map((r) => `${r.label} (${r.error ?? 'none meets the criteria'})`).join('; ')}.`, { color: RED });
  for (const r of rows) r.pairs.forEach((x, i) => {
    p.h(one ? `Pair ${i + 1}` : `${r.label}${r.gene && r.gene !== r.label ? ` ${r.gene}` : ''}`, 130);
    if (!one && r.product) p.p(r.product, { color: MUTED });
    pairBlock(p, x, one);
  });
  criteria(p);
  p.h('References');
  for (const r of refLines('santalucia1998', 'untergasser2012')) p.p(r, { size: 8, color: MUTED });
  await finish(p, one ? `${rows[0].label}_primers` : `${g.name}_primers_${rows.length}_genes`);
});

export const exportCheckReport = (r: Check) => guard(async () => {
  const p = await start('Check of existing primers', `${app.genome!.name} · ${today()} · GBX ${__APP_VERSION__}`);
  const n = r.primers.length === 1 ? ['Primer'] : ['Forward', 'Reverse'];
  oligoTable(p, r.primers.map((x, i) => ({ n: n[i], p: x })));
  for (const [i, x] of r.primers.entries()) for (const t of x.notes) p.p(`${n[i]}: ${t}`, { color: RED, size: 8.5 });
  p.p(`Anneal at ${r.annealing} °C to start.${r.dimer ? ` Difference between the two Tm: ${r.tmDiff.toFixed(1)} °C. Dimer between the primers: ${dgText(r.dimer)}.` : ''}`);
  p.h(`Products on the genome: ${r.products.length}`);
  if (r.products.length) productTable(p, r.products);
  else p.p('No product expected within 5 kb.');
  if (r.primers.length === 1 && r.sites[0].length) p.table([{ title: 'Site', w: 50 }, { title: 'Strand', w: 12 }, { title: 'Mismatches', w: 18, right: true }, { title: 'of which at the 3′ end', w: 20, right: true }], r.sites[0].slice(0, 40).map((s) => [place({ record: s.record, start: s.start, end: s.start + r.primers[0].seq.length }), s.strand > 0 ? '+' : '−', String(s.mismatches), String(s.mismatches3)]));
  p.h('Structures');
  structures(p, [...r.primers.flatMap((x, i) => [{ t: `${n[i]}, hairpin`, s: x.hairpin }, { t: `${n[i]}, self-dimer`, s: x.selfDimer }]), ...(r.dimer ? [{ t: 'Forward with reverse', s: r.dimer }] : [])]);
  criteria(p);
  p.h('References');
  for (const r of refLines('santalucia1998', 'untergasser2012')) p.p(r, { size: 8, color: MUTED });
  await finish(p, 'primer_check');
});

// ---------- one gene ----------

export const exportGeneReport = (d: FeatureDetail) => guard(async () => {
  const g = app.genome!, f = d.feature;
  const q = (k: string) => d.qualifiers.find(([n]) => n === k)?.[1] ?? '';
  const tag = q('locus_tag') || f.name;
  const p = await start(f.name === tag ? tag : `${f.name} (${tag})`, `${q('product') || kindStyle(f.kind).label} · ${g.name} · ${today()} · GBX ${__APP_VERSION__}`);
  p.table([{ title: 'Position', w: 40 }, { title: 'Strand', w: 12 }, { title: 'Length', w: 25 }, { title: 'Type', w: 20 }], [[`${d.recordName}:${num(f.start + 1)}–${num(f.end)}`, f.strand > 0 ? '+' : f.strand < 0 ? '−' : '—', `${num(d.length)} nt${d.protein ? `, ${num(d.protein.replace(/\*+$/, '').length)} aa` : ''}`, `${kindStyle(f.kind).label}${f.pseudo ? ', pseudogene' : ''}`]]);

  // neighbours
  const len = g.records[f.record].length, pad = Math.max(3000, (f.end - f.start) * 1.2);
  const a = Math.max(0, f.start - pad), b = Math.min(len, f.end + pad);
  const near = await call<{ features: FeatureLite[] }>('get_features', { genomeId: g.id, record: f.record, start: Math.floor(a), end: Math.ceil(b) });
  const kinds = near.features.filter((x) => !['source', 'region', 'gene'].includes(x.kind) && x.end - x.start < 60_000);
  const genes = kinds.length ? kinds : near.features;
  p.h('Position in the genome', 140);
  p.figures(74, [{ caption: `${num(Math.floor(a) + 1)}–${num(Math.ceil(b))} of ${d.recordName}. Arrows above the line are on the + strand, below on the − strand; this gene is outlined.`, draw: (r) => {
    r.l = 0; r.r = 0; r.range(a, b, 0, 1);
    const mid = r.oy + 34;
    r.line(r.ox, mid, r.ox + r.w, mid, MUTED);
    for (const x of genes) {
      const x0 = Math.max(r.ox, r.x(x.start)), x1 = Math.min(r.ox + r.w, r.x(x.end)), y = x.strand < 0 ? mid + 3 : mid - 15, h = 12;
      if (x1 <= x0) continue;
      const tip = Math.min(5, (x1 - x0) / 2);
      const pts = x.strand < 0 ? [[x0, y + h / 2], [x0 + tip, y], [x1, y], [x1, y + h], [x0 + tip, y + h]] : [[x0, y], [x1 - tip, y], [x1, y + h / 2], [x1 - tip, y + h], [x0, y + h]];
      const mine = x.id === f.id;
      p.d.setFillColor(kindStyle(x.kind).fill).setDrawColor(mine ? INK : LINE).setLineWidth(mine ? 1.4 : 0.4);
      p.d.lines(pts.slice(1).map((t, i) => [t[0] - pts[i][0], t[1] - pts[i][1]]), pts[0][0], pts[0][1], [1, 1], 'FD', true);
      const n = x.gene || x.name;
      if (x1 - x0 > n.length * 3.6) r.text(n, (x0 + x1) / 2, x.strand < 0 ? y + h + 8 : y - 3, { align: 'center', size: 6.5, bold: mine });
    }
    for (const t of ticks(a, b, 6)) { r.line(r.x(t.v), r.oy + 62, r.x(t.v), r.oy + 65, MUTED); if (r.x(t.v) > r.ox + 20 && r.x(t.v) < r.ox + r.w - 20) r.text(t.t, r.x(t.v), r.oy + 72, { align: 'center', size: 6, color: MUTED }); }
  } }]);

  const quals = d.qualifiers.filter(([k]) => k !== 'translation');
  if (quals.length) { p.h('Annotation'); p.table([{ title: 'Qualifier', w: 20 }, { title: 'Value', w: 80 }], quals.map(([k, v]) => [{ t: k, bold: true }, v || 'yes'])); }

  // expression
  const c = rna.counts, i = c?.row.get(f.id);
  if (c && i !== undefined) {
    const lengths = c.features.map((x) => x.length);
    const all = normalizedAll(c.counts, lengths, rna.unit), tpm = normalizedAll(c.counts, lengths, 'tpm'), rpkm = normalizedAll(c.counts, lengths, 'rpkm'), nrm = normalizedAll(c.counts, lengths, 'norm');
    const order = conditions();
    const s = c.samples.map((x, j) => ({ j, name: rna.samples.find((y) => y.id === x.id)?.name ?? x.name, cond: rna.samples.find((y) => y.id === x.id)?.condition ?? '' })).sort((x, y) => order.indexOf(x.cond) - order.indexOf(y.cond));
    p.h('Expression (RNA-seq)', 190);
    p.figures(130, [{ caption: `${UNIT_LABEL[rna.unit]} of each sample.`, draw: (r) => {
      const top = Math.max(1e-9, ...s.map((x) => all[x.j][i])) * 1.08;
      r.range(0, s.length, 0, top);
      r.b = 30;
      s.forEach((x, k) => { const x0 = r.x(k + 0.15), x1 = r.x(k + 0.85); r.rect(x0, r.y(all[x.j][i]), x1 - x0, r.y(0) - r.y(all[x.j][i]), conditionColor(x.cond)); r.text(x.name.slice(0, Math.max(3, Math.floor((x1 - x0) / 3))), (x0 + x1) / 2, r.y(0) + 9, { align: 'center', size: 6.5 }); });
      r.axes([], ticks(0, top, 4), '', UNIT_LABEL[rna.unit]);
    } }]);
    p.table([{ title: 'Sample', w: 25 }, { title: 'Condition', w: 20 }, { title: 'Reads', w: 13, right: true }, { title: 'Normalised', w: 14, right: true }, { title: 'TPM', w: 14, right: true }, { title: 'RPKM', w: 14, right: true }], s.map((x) => [x.name, { t: x.cond, color: conditionColor(x.cond) }, num(c.counts[x.j][i]), mean1(nrm[x.j][i]), mean1(tpm[x.j][i]), mean1(rpkm[x.j][i])]));
    const de = currentDe(), k = de?.row.get(f.id);
    if (de && k !== undefined) {
      const x = de.genes[k];
      p.p(`${de.b} against ${de.a}: log2 fold change ${dec(x.log2fc)}${x.lfcSe ? ` ± ${dec(x.lfcSe)} (standard error)` : ''}, adjusted p-value ${x.outlier ? 'not available: one sample has an extreme count' : fp(x.padj)}. ${de.method}.`);
    }
  }

  const pr = designs.byTarget[`${g.id}:${app.version}:f${f.id}`]?.pairs?.[0];
  if (pr) { p.h('Primers', 140); pairBlock(p, pr, false); }

  const dm = d.protein ? domains.by[domainKey(d.protein)] : undefined;
  if (dm?.status === 'done' && dm.domains.length) {
    p.h('Protein domains');
    p.table([{ title: 'Accession', w: 20 }, { title: 'Name', w: 37 }, { title: 'Database', w: 15 }, { title: 'InterPro', w: 13 }, { title: 'Residues', w: 12 }, { title: 'E-value', w: 10, right: true }], (dm.domains.some((x) => x.interpro || /^pfam$/i.test(x.database)) ? dm.domains.filter((x) => x.interpro || /^pfam$/i.test(x.database)) : dm.domains).map((x) => [{ t: x.accession, bold: true }, x.name, x.database, x.interpro ?? '—', `${x.start}–${x.end}`, x.evalue === null ? '—' : x.evalue.toExponential(1)]), 7.5);
    p.p(`Source: ${dm.source}, ${today()}. Cite InterPro and the member databases when you publish.`, { size: 8, color: MUTED });
  }

  const block = (s: string) => { const o: string[] = []; for (let k = 0; k < s.length; k += 60) o.push(`${String(k + 1).padStart(6)}  ${(s.slice(k, k + 60).match(/.{1,10}/g) ?? []).join(' ')}`); return o; };
  if (d.protein) { p.h(`Protein, ${num(d.protein.replace(/\*+$/, '').length)} aa`); p.mono(block(d.protein)); }
  if (d.nucleotides) { p.h(`DNA of the gene, ${num(d.length)} nt, 5′→3′`); p.mono(block(d.nucleotides)); if (d.nucleotidesTruncated) p.p('Only the first part of the sequence is printed.', { size: 8 }); }
  await finish(p, `${tag}_gene_sheet`);
});

// ---------- the whole genome ----------

interface GenomeSummary {
  name: string; totalLength: number; n50: number; largest: number; gc: number | null; genes: number; cds: number; rrna: number; trna: number; tmrna: number; ncrna: number; pseudo: number;
  coding: number; genesPerKb: number; cdsMean: number; cdsMedian: number; cdsShortest: number; cdsLongest: number; hypothetical: number; plusStrand: number; kinds: [string, number][];
  records: { name: string; description: string; length: number; circular: boolean; gc: number | null; genes: number; coding: number }[];
  codons: { gc3: number; cai: number; enc: number; reference: string; table: number; starts: [string, number][]; stops: [string, number][] } | null;
}

export const exportGenomeReport = () => guard(async () => {
  const g = app.genome!;
  const s = await call<GenomeSummary>('genome_summary', { genomeId: g.id });
  const p = await start('Genome report', `${g.name} · ${today()} · GBX ${__APP_VERSION__}`);
  const pct = (v: number | null) => (v === null ? '—' : `${v.toFixed(1)}%`);
  const share = (n: number, of: number) => (of ? `${num(n)} (${((100 * n) / of).toFixed(1)}%)` : num(n));
  p.h('In short');
  p.table([{ title: 'Feature', w: 60 }, { title: 'Value', w: 60 }], [
    ['Total length', `${num(s.totalLength)} bp`],
    ['Sequences (chromosomes, plasmids or contigs)', num(s.records.length)],
    ...(s.records.length > 1 ? [['Largest sequence', `${num(s.largest)} bp`], ['N50 (half of the genome is in sequences at least this long)', `${num(s.n50)} bp`]] : []),
    ['GC content', pct(s.gc)],
    ['Genes', num(s.genes)],
    ['Protein-coding genes (CDS)', num(s.cds)],
    ['rRNA / tRNA / tmRNA / other RNA genes', `${num(s.rrna)} / ${num(s.trna)} / ${num(s.tmrna)} / ${num(s.ncrna)}`],
    ['Pseudogenes', num(s.pseudo)],
    ['Part of the genome covered by genes (coding density)', pct(s.coding)],
    ['Genes per 1,000 bp', s.genesPerKb.toFixed(2)],
    ['Genes on the forward strand', share(s.plusStrand, s.genes)],
    ['CDS length: mean / median / shortest / longest', `${num(Math.round(s.cdsMean))} / ${num(s.cdsMedian)} / ${num(s.cdsShortest)} / ${num(s.cdsLongest)} bp`],
    ['CDS with no known function in the annotation (hypothetical, DUF, uncharacterized)', share(s.hypothetical, s.cds)],
  ]);

  // map of the largest sequence
  const ri = s.records.reduce((b, r, i) => (r.length > s.records[b].length ? i : b), 0), rec = s.records[ri];
  const feats = (await call<{ features: FeatureLite[] }>('get_features', { genomeId: g.id, record: ri, start: 0, end: rec.length, limit: 200000 })).features.filter((f) => f.kind !== 'source' && f.kind !== 'gene');
  if (feats.length && rec.length > 0) {
    p.h(`Map of ${rec.name}`, 250);
    p.figures(230, [{ caption: `${rec.circular ? 'Circular' : 'Linear'} sequence of ${num(rec.length)} bp, position 1 at the top, clockwise. Outer ring: genes on the forward strand; inner ring: genes on the reverse strand. Colours as in the genome view (RNA genes stand out).`, draw: (f) => {
      const cx = f.ox + f.w / 2, cy = f.oy + f.h / 2, R = Math.min(f.w, f.h) / 2 - 16;
      const pt = (pos: number, r: number) => { const a = (2 * Math.PI * pos) / rec.length - Math.PI / 2; return [cx + r * Math.cos(a), cy + r * Math.sin(a)] as const; };
      const arc = (a: number, b: number, r: number, color: string, w: number) => {
        const n = Math.max(1, Math.ceil(((b - a) / rec.length) * 360));
        for (let i = 0; i < n; i++) { const [x1, y1] = pt(a + ((b - a) * i) / n, r), [x2, y2] = pt(a + ((b - a) * (i + 1)) / n, r); f.line(x1, y1, x2, y2, color, w); }
      };
      arc(0, rec.length, R - 5, LINE, 0.5);
      for (const x of feats) arc(x.start, Math.max(x.end, x.start + rec.length / 2000), x.strand < 0 ? R - 10 : R, kindStyle(x.kind).fill, 7);
      const stepBp = ticks(0, rec.length, 8);
      for (const t of stepBp) if (t.v < rec.length * 0.97) { const [x1, y1] = pt(t.v, R + 5), [x2, y2] = pt(t.v, R + 9), [tx, ty] = pt(t.v, R - 26); f.line(x1, y1, x2, y2, MUTED, 0.6); f.text(t.v >= 1e6 ? `${(t.v / 1e6).toFixed(1)} Mb` : t.v >= 1e3 ? `${Math.round(t.v / 1e3)} kb` : String(t.v), tx, ty + 2, { size: 7, align: 'center', color: MUTED }); }
      f.text(rec.name, cx, cy - 2, { size: 10, align: 'center', bold: true });
      f.text(`${num(rec.length)} bp · GC ${pct(rec.gc)}`, cx, cy + 10, { size: 8, align: 'center', color: MUTED });
    } }]);
  }

  if (s.records.length > 1) {
    p.h('Sequences');
    const list = [...s.records].sort((a, b) => b.length - a.length);
    p.table([{ title: 'Name', w: 34 }, { title: 'Length (bp)', w: 20, right: true }, { title: 'Shape', w: 14 }, { title: 'GC', w: 12, right: true }, { title: 'Genes', w: 12, right: true }, { title: 'Covered by genes', w: 20, right: true }, { title: 'Description', w: 60 }],
      list.slice(0, 60).map((r) => [r.name, num(r.length), r.circular ? 'circular' : 'linear', pct(r.gc), num(r.genes), pct(r.coding), r.description.slice(0, 70)]));
    if (list.length > 60) p.p(`The 60 longest of ${num(list.length)} sequences are listed.`, { size: 8.5, color: MUTED });
  }
  p.h('Annotated features by type');
  p.table([{ title: 'Type', w: 50 }, { title: 'Number', w: 20, right: true }], s.kinds.filter(([k]) => k !== 'source').map(([k, n]) => [`${kindStyle(k).label} (${k})`, num(n)]));
  if (s.codons) {
    const c = s.codons, list = (v: [string, number][]) => { const t = v.reduce((a, [, n]) => a + n, 0); return v.map(([k, n]) => `${k} ${((100 * n) / t).toFixed(1)}%`).join(', '); };
    p.h('Codon use');
    p.table([{ title: 'Measure', w: 70 }, { title: 'Value', w: 50 }], [
      ['Start codons', list(c.starts)], ['Stop codons', list(c.stops)],
      ['GC at the third codon position (mean of the genes)', `${(100 * c.gc3).toFixed(1)}%`.replace(/^(\d{3,})/, '$1')],
      ['Effective number of codons (20 = one codon per amino acid, 61 = all used equally)', c.enc.toFixed(1)],
      [`Codon adaptation index, mean (reference: ${c.reference})`, c.cai.toFixed(2)],
      ['Genetic code', `table ${c.table}`],
    ]);
  }
  p.h('How these numbers are obtained');
  p.p(`Everything is counted from the annotation in the file (${g.name}); GBX does not predict or annotate genes here. A gene is one locus: features that share a locus tag count once. Coding density is the share of bases covered by at least one gene. Pseudogenes are features marked /pseudo or /pseudogene. "No known function" is read from the product text. The per-gene codon table is in Analysis > Codon usage.`, { size: 8.5, color: MUTED });
  p.h('References');
  for (const r of refLines('sharp1987', 'wright1990')) p.p(r, { size: 8, color: MUTED });
  await finish(p, `${g.name}_genome_report`);
});
