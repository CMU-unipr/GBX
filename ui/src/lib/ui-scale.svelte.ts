// Interface size. On a 4K monitor with the operating system at 100% scaling the
// window is ~3840 CSS pixels wide and 14 px text is physically tiny; GBX then
// enlarges the whole interface (like the browser zoom), so text, buttons and
// plots keep a comfortable size. Users can also choose a fixed size.
import { isDesktop } from './api';

export const UI_SCALES: [number, string][] = [
  [0, 'Automatic'],
  [1, '100%'],
  [1.15, '115%'],
  [1.25, '125%'],
  [1.5, '150%'],
  [1.75, '175%'],
  [2, '200%'],
];

/** Zoom chosen by "Automatic": based on the screen width in CSS pixels. */
export function autoScale(): number {
  const w = Math.max(window.screen?.width ?? 0, window.innerWidth);
  if (w >= 3400) return 1.5; // 4K at 100% system scaling
  if (w >= 2800) return 1.25; // 3K-ish or 4K at 125%
  return 1;
}

let applied = 1;
/** CSS zoom applied to the page (web fallback only; the desktop app zooms the webview itself). */
export const uiZoom = $state({ css: 1 });

export async function applyUiScale(setting: number): Promise<number> {
  const factor = setting > 0 ? setting : autoScale();
  if (Math.abs(factor - applied) < 1e-3 && factor === 1) return factor;
  applied = factor;
  if (isDesktop) {
    try {
      const { getCurrentWebview } = await import('@tauri-apps/api/webview');
      await getCurrentWebview().setZoom(factor);
      document.documentElement.style.removeProperty('zoom');
      uiZoom.css = 1;
      return factor;
    } catch {
      /* fall back to CSS zoom */
    }
  }
  if (factor === 1) document.documentElement.style.removeProperty('zoom');
  else document.documentElement.style.setProperty('zoom', String(factor));
  uiZoom.css = factor;
  return factor;
}

export function currentUiScale(): number {
  return applied;
}

// With the CSS-zoom fallback, mouse positions and getBoundingClientRect() are in
// screen pixels while `left`/`top` and canvas drawing use page pixels: divide by the zoom.
/** a screen-pixel length or position in page pixels */
export const unzoom = (v: number) => v / uiZoom.css;
/** an element's box in page pixels (for fixed-position menus and the tour) */
export function layoutRect(el: Element): DOMRect {
  const r = el.getBoundingClientRect();
  const z = uiZoom.css;
  return z === 1 ? r : new DOMRect(r.x / z, r.y / z, r.width / z, r.height / z);
}
/** window size in page pixels */
export const viewport = () => ({ w: window.innerWidth / uiZoom.css, h: window.innerHeight / uiZoom.css });
