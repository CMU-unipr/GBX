// Figure export: PNG of canvases, SVG and PNG of the SVG plots.

import { call, isDesktop, saveText } from './api';
import { notify } from './store.svelte';

/** Save binary data: save dialog on desktop, download in a browser. */
export async function saveBinary(suggestedName: string, bytes: Uint8Array, ext: string, label: string): Promise<boolean> {
  if (isDesktop) {
    const { save } = await import('@tauri-apps/plugin-dialog');
    const path = await save({ defaultPath: suggestedName, filters: [{ name: label, extensions: [ext] }] });
    if (!path) return false;
    let bin = '';
    for (let i = 0; i < bytes.length; i += 0x8000) bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
    await call('write_base64', { path, text: btoa(bin) });
    return true;
  }
  const url = URL.createObjectURL(new Blob([bytes as BlobPart], { type: ext === 'png' ? 'image/png' : 'application/octet-stream' }));
  const a = document.createElement('a');
  a.href = url;
  a.download = suggestedName;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  return true;
}

export function canvasPng(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  return new Promise((resolve, reject) =>
    canvas.toBlob((b) => (b ? b.arrayBuffer().then((x) => resolve(new Uint8Array(x))) : reject(new Error('cannot encode the image'))), 'image/png'),
  );
}

const STYLE_PROPS = [
  'fill',
  'fill-opacity',
  'stroke',
  'stroke-width',
  'stroke-dasharray',
  'stroke-opacity',
  'opacity',
  'font-family',
  'font-size',
  'font-weight',
  'text-anchor',
  'dominant-baseline',
];

/** Standalone SVG text of a plot, with computed colours and fonts written inline. */
export function svgString(svg: SVGSVGElement, background: string | null = null): string {
  const clone = svg.cloneNode(true) as SVGSVGElement;
  const src = [svg, ...Array.from(svg.querySelectorAll('*'))] as Element[];
  const dst = [clone, ...Array.from(clone.querySelectorAll('*'))] as Element[];
  src.forEach((el, i) => {
    const cs = getComputedStyle(el);
    const d = dst[i] as SVGElement;
    const parts: string[] = [];
    for (const p of STYLE_PROPS) {
      const v = cs.getPropertyValue(p);
      if (v) parts.push(`${p}:${v}`);
    }
    d.setAttribute('style', parts.join(';'));
    d.removeAttribute('class');
  });
  const r = svg.getBoundingClientRect();
  const vb = svg.viewBox.baseVal;
  const w = vb && vb.width ? vb.width : r.width;
  const h = vb && vb.height ? vb.height : r.height;
  clone.setAttribute('xmlns', 'http://www.w3.org/2000/svg');
  clone.setAttribute('width', String(Math.round(w)));
  clone.setAttribute('height', String(Math.round(h)));
  if (!vb || !vb.width) clone.setAttribute('viewBox', `0 0 ${Math.round(w)} ${Math.round(h)}`);
  clone.removeAttribute('style');
  if (background) {
    const bg = document.createElementNS('http://www.w3.org/2000/svg', 'rect');
    bg.setAttribute('x', vb && vb.width ? String(vb.x) : '0');
    bg.setAttribute('y', vb && vb.width ? String(vb.y) : '0');
    bg.setAttribute('width', String(w));
    bg.setAttribute('height', String(h));
    bg.setAttribute('fill', background);
    clone.insertBefore(bg, clone.firstChild);
  }
  return '<?xml version="1.0" encoding="UTF-8"?>\n' + new XMLSerializer().serializeToString(clone);
}

/** PNG of an SVG plot at `scale` times its size. */
export async function svgPng(svg: SVGSVGElement, scale = 3, background = '#ffffff'): Promise<Uint8Array> {
  const text = svgString(svg, background);
  const vb = svg.viewBox.baseVal;
  const r = svg.getBoundingClientRect();
  const w = vb && vb.width ? vb.width : r.width;
  const h = vb && vb.height ? vb.height : r.height;
  const img = new Image();
  const url = URL.createObjectURL(new Blob([text], { type: 'image/svg+xml' }));
  try {
    await new Promise<void>((res, rej) => {
      img.onload = () => res();
      img.onerror = () => rej(new Error('cannot draw the plot'));
      img.src = url;
    });
    const c = document.createElement('canvas');
    c.width = Math.round(w * scale);
    c.height = Math.round(h * scale);
    const ctx = c.getContext('2d')!;
    ctx.drawImage(img, 0, 0, c.width, c.height);
    return await canvasPng(c);
  } finally {
    URL.revokeObjectURL(url);
  }
}

function surface(): string {
  return getComputedStyle(document.documentElement).getPropertyValue('--surface').trim() || '#ffffff';
}

/** Ask where to save a plot and write it as SVG or PNG. */
export async function exportPlot(svg: SVGSVGElement | undefined | null, baseName: string, kind: 'svg' | 'png') {
  if (!svg) return;
  try {
    const ok =
      kind === 'svg'
        ? await saveText(`${baseName}.svg`, svgString(svg, surface()), 'svg', 'SVG image')
        : await saveBinary(`${baseName}.png`, await svgPng(svg, 3, surface()), 'png', 'PNG image');
    if (ok) notify(`Saved ${baseName}.${kind}`);
  } catch (e) {
    notify(`Cannot save the figure: ${e instanceof Error ? e.message : e}`, 'error');
  }
}

/** File-name friendly version of a text. */
export function slug(s: string): string {
  return s.replace(/\.(gb|gbk|gbff|genbank|embl|gff3?|fa|fasta|fna)(\.gz)?$/i, '').replace(/[^A-Za-z0-9._-]+/g, '_').slice(0, 80);
}
