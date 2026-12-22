// A small layout engine on top of jsPDF: headings, paragraphs, tables that
// continue on the next page, and vector figures. A4, points.
import type { jsPDF } from 'jspdf';

export type Cell = string | { t: string; color?: string; bold?: boolean; mono?: boolean };
export interface Column { title: string; w: number; right?: boolean; mono?: boolean }
export const INK = '#1d2430', MUTED = '#5f6b7a', LINE = '#cfd6df', SOFT = '#f2f5f8', RED = '#c0392b', BLUE = '#2563a8', TEAL = '#0e7c7b';

export class Pdf {
  readonly W = 595.28;
  readonly H = 841.89;
  readonly L = 45;
  readonly R = 45;
  y = 50;
  constructor(readonly d: jsPDF, private foot: string) {}
  static async create(title: string, foot: string): Promise<Pdf> {
    const [{ jsPDF }, fonts] = await Promise.all([import('jspdf'), import('./report-fonts')]);
    const d = new jsPDF({ unit: 'pt', format: 'a4', compress: true });
    for (const [name, style, data] of [['gbx', 'normal', fonts.REGULAR], ['gbx', 'bold', fonts.BOLD], ['gbxmono', 'normal', fonts.MONO]] as const) {
      d.addFileToVFS(`${name}-${style}.ttf`, data);
      d.addFont(`${name}-${style}.ttf`, name, style);
    }
    d.setProperties({ title, creator: 'GBX', subject: foot });
    return new Pdf(d, foot);
  }
  get width() { return this.W - this.L - this.R; }
  font(size: number, bold = false, color = INK, mono = false) {
    this.d.setFont(mono ? 'gbxmono' : 'gbx', bold && !mono ? 'bold' : 'normal').setFontSize(size).setTextColor(color);
  }
  /** start a new page unless `h` points are left */
  room(h: number) {
    if (this.y + h > this.H - 52) { this.d.addPage(); this.y = 50; }
  }
  gap(h: number) { this.y += h; }
  title(text: string, sub: string) {
    this.d.setFillColor(TEAL).rect(0, 0, this.W, 6, 'F');
    this.font(20, true);
    for (const l of this.d.splitTextToSize(text, this.width) as string[]) { this.d.text(l, this.L, this.y + 10); this.y += 25; }
    this.font(9.5, false, MUTED);
    for (const l of this.d.splitTextToSize(sub, this.width) as string[]) { this.d.text(l, this.L, this.y); this.y += 13; }
    this.y += 8;
  }
  h(text: string, keep = 90) {
    this.y += 10;
    this.room(keep);
    this.font(13, true, TEAL);
    this.d.text(text, this.L, this.y + 9);
    this.y += 21;
  }
  h2(text: string, keep = 60) {
    this.y += 4;
    this.room(keep);
    this.font(10.5, true);
    this.d.text(text, this.L, this.y + 8);
    this.y += 16;
  }
  p(text: string, o: { size?: number; color?: string; bold?: boolean; indent?: number } = {}) {
    const size = o.size ?? 9.5, x = this.L + (o.indent ?? 0);
    this.font(size, o.bold, o.color);
    for (const l of this.d.splitTextToSize(text, this.width - (o.indent ?? 0)) as string[]) {
      this.room(size * 1.4);
      this.font(size, o.bold, o.color);
      this.d.text(l, x, this.y + size);
      this.y += size * 1.4;
    }
    this.y += 4;
  }
  mono(lines: string[], size = 7.5) {
    for (const l of lines) {
      this.room(size * 1.3);
      this.font(size, false, INK, true);
      this.d.text(l, this.L + 8, this.y + size);
      this.y += size * 1.25;
    }
    this.y += 4;
  }
  /** columns share the width in proportion to `w` */
  table(cols: Column[], rows: Cell[][], size = 8) {
    const sum = cols.reduce((a, c) => a + c.w, 0), w = cols.map((c) => (c.w / sum) * this.width);
    const lh = size * 1.28, pad = 3;
    const header = () => {
      this.font(size, true);
      const hl = cols.map((c, i) => this.d.splitTextToSize(c.title, w[i] - 2 * pad) as string[]);
      const h = Math.max(...hl.map((l) => l.length)) * lh + 5;
      this.d.setFillColor(SOFT).rect(this.L, this.y, this.width, h, 'F');
      let x = this.L;
      hl.forEach((l, i) => { l.forEach((t, k) => this.d.text(t, cols[i].right ? x + w[i] - pad : x + pad, this.y + size + 1.5 + k * lh, { align: cols[i].right ? 'right' : 'left' })); x += w[i]; });
      this.y += h;
    };
    this.room(lh * 3 + 12);
    header();
    for (const r of rows) {
      const cells = r.map((c) => (typeof c === 'string' ? { t: c } : c) as Exclude<Cell, string>);
      const lines = cells.map((c, i) => { this.font(size, c.bold, INK, c.mono ?? cols[i].mono); return this.d.splitTextToSize(c.t, w[i] - 2 * pad) as string[]; });
      const h = Math.max(...lines.map((l) => l.length)) * lh + 3.5;
      if (this.y + h > this.H - 52) { this.d.addPage(); this.y = 50; header(); }
      let x = this.L;
      cells.forEach((c, i) => {
        this.font(size, c.bold, c.color ?? INK, c.mono ?? cols[i].mono);
        lines[i].forEach((t, k) => this.d.text(t, cols[i].right ? x + w[i] - pad : x + pad, this.y + size + 0.8 + k * lh, { align: cols[i].right ? 'right' : 'left' }));
        x += w[i];
      });
      this.y += h;
      this.d.setDrawColor(LINE).setLineWidth(0.4).line(this.L, this.y, this.L + this.width, this.y);
    }
    this.y += 8;
  }
  /** a row of figures side by side, each with its caption below */
  figures(h: number, figs: { caption: string; draw: (f: Frame) => void }[]) {
    const g = 18, w = (this.width - g * (figs.length - 1)) / figs.length;
    this.font(8, false, MUTED);
    const caps = figs.map((f) => this.d.splitTextToSize(f.caption, w) as string[]);
    const ch = Math.max(...caps.map((c) => c.length)) * 10.5;
    this.room(h + ch + 8);
    figs.forEach((f, i) => {
      const x = this.L + i * (w + g);
      f.draw(new Frame(this, x, this.y, w, h));
      this.font(8, false, MUTED);
      caps[i].forEach((t, k) => this.d.text(t, x, this.y + h + 10 + k * 10.5));
    });
    this.y += h + ch + 12;
  }
  bytes(): Uint8Array {
    const n = this.d.getNumberOfPages();
    for (let i = 1; i <= n; i++) {
      this.d.setPage(i);
      this.font(7.5, false, MUTED);
      this.d.text((this.d.splitTextToSize(this.foot, this.width - 60) as string[])[0], this.L, this.H - 26);
      this.d.text(`${i} / ${n}`, this.W - this.R, this.H - 26, { align: 'right' });
    }
    return new Uint8Array(this.d.output('arraybuffer'));
  }
}

/** Drawing area of one figure; plot coordinates through `x()` and `y()`. */
export class Frame {
  l = 34; r = 6; t = 6; b = 26;
  x0 = 0; x1 = 1; y0 = 0; y1 = 1;
  constructor(readonly p: Pdf, readonly ox: number, readonly oy: number, readonly w: number, readonly h: number) {}
  range(x0: number, x1: number, y0: number, y1: number) { [this.x0, this.x1, this.y0, this.y1] = [x0, x1 === x0 ? x0 + 1 : x1, y0, y1 === y0 ? y0 + 1 : y1]; }
  x(v: number) { return this.ox + this.l + ((v - this.x0) / (this.x1 - this.x0)) * (this.w - this.l - this.r); }
  y(v: number) { return this.oy + this.h - this.b - ((v - this.y0) / (this.y1 - this.y0)) * (this.h - this.t - this.b); }
  text(t: string, x: number, y: number, o: { size?: number; align?: 'left' | 'center' | 'right'; color?: string; bold?: boolean; angle?: number } = {}) {
    this.p.font(o.size ?? 7, o.bold, o.color ?? INK);
    this.p.d.text(t, x, y, { align: o.align ?? 'left', angle: o.angle ?? 0 });
  }
  line(x1: number, y1: number, x2: number, y2: number, color = LINE, width = 0.6, dash: number[] = []) {
    this.p.d.setDrawColor(color).setLineWidth(width).setLineDashPattern(dash, 0).line(x1, y1, x2, y2).setLineDashPattern([], 0);
  }
  rect(x: number, y: number, w: number, h: number, color: string) { if (w > 0 && h > 0) this.p.d.setFillColor(color).rect(x, y, w, h, 'F'); }
  dot(x: number, y: number, r: number, color: string) { this.p.d.setFillColor(color).circle(x, y, r, 'F'); }
  axes(xt: { v: number; t: string }[], yt: { v: number; t: string }[], xl: string, yl: string) {
    const bx = this.ox + this.l, by = this.oy + this.h - this.b;
    this.line(bx, by, this.ox + this.w - this.r, by, MUTED);
    this.line(bx, by, bx, this.oy + this.t, MUTED);
    for (const k of xt) { this.line(this.x(k.v), by, this.x(k.v), by + 2.5, MUTED); this.text(k.t, this.x(k.v), by + 10, { align: 'center', color: MUTED, size: 6.5 }); }
    for (const k of yt) { this.line(bx - 2.5, this.y(k.v), bx, this.y(k.v), MUTED); this.text(k.t, bx - 4, this.y(k.v) + 2.3, { align: 'right', color: MUTED, size: 6.5 }); }
    this.text(xl, (bx + this.ox + this.w - this.r) / 2, this.oy + this.h - 4, { align: 'center', size: 7.5 });
    const c = (by + this.oy + this.t) / 2;
    this.p.font(7.5, false, INK);
    this.p.d.text(yl, this.ox + 7, c + this.p.d.getTextWidth(yl) / 2, { angle: 90 });
  }
}

/** Round tick positions between two values. */
export function ticks(a: number, b: number, n = 5): { v: number; t: string }[] {
  const raw = (b - a) / n, mag = 10 ** Math.floor(Math.log10(raw || 1)), k = raw / mag;
  const step = (k < 1.5 ? 1 : k < 3.5 ? 2 : k < 7.5 ? 5 : 10) * mag;
  const out = [];
  for (let v = Math.ceil(a / step) * step; v <= b + step * 1e-6; v += step) out.push({ v, t: (Math.abs(v) < step / 1e6 ? 0 : v).toLocaleString('en-US', { maximumFractionDigits: 3 }) });
  return out;
}
