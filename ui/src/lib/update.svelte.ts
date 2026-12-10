// "Is there a newer GBX?" — asks GitHub for the latest published release.
// Only the release number is requested: nothing about the user's files is sent.
import { isDesktop } from './api';
import { app } from './store.svelte';

const REPO = 'CMU-unipr/GBX';
const API = `https://api.github.com/repos/${REPO}/releases/latest`;
const RELEASES = `https://github.com/${REPO}/releases/latest`;
const DAY = 20 * 3600 * 1000;

declare const __APP_VERSION__: string;

export const update = $state({
  current: typeof __APP_VERSION__ === 'string' ? __APP_VERSION__ : '0.0.0',
  latest: '',
  url: RELEASES,
  date: '',
  /** a newer release exists and the user has not set it aside */
  available: false,
  checking: false,
  /** result of the last check, in words (for Settings) */
  status: '',
});

/** numeric comparison of "1.2.10" style versions; a leading "v" is ignored */
export function newer(a: string, b: string): boolean {
  const p = (v: string) => v.replace(/^v/i, '').split(/[.+-]/).slice(0, 3).map((x) => parseInt(x, 10) || 0);
  const [x, y] = [p(a), p(b)];
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  return false;
}

function store(k: string, v?: string): string | null {
  try {
    if (v === undefined) return localStorage.getItem(k);
    localStorage.setItem(k, v);
  } catch {
    /* storage unavailable */
  }
  return null;
}

function apply(tag: string, url: string, date: string, manual: boolean) {
  update.latest = tag.replace(/^v/i, '');
  update.url = url || RELEASES;
  update.date = date;
  const isNew = newer(update.latest, update.current);
  update.available = isNew && (manual || store('gbx.update.skip') !== update.latest);
  update.status = isNew ? `GBX ${update.latest} is available (you have ${update.current}).` : `GBX ${update.current} is the latest version.`;
}

/**
 * Check GitHub for a newer release. At start-up (manual = false) it runs only in the
 * desktop app, only when enabled in Settings, and at most once a day; offline it stays silent.
 */
export async function checkForUpdate(manual = false) {
  if (isDesktop) {
    try {
      const { getVersion } = await import('@tauri-apps/api/app');
      update.current = await getVersion();
    } catch {
      /* keep the build-time version */
    }
  }
  if (!manual) {
    if (!isDesktop || app.settings.checkUpdates === false) return;
    const cached = store('gbx.update.last');
    if (cached) {
      try {
        const c = JSON.parse(cached);
        if (Date.now() - c.at < DAY) {
          apply(c.tag, c.url, c.date, false);
          return;
        }
      } catch {
        /* check again */
      }
    }
  }
  update.checking = true;
  if (manual) update.status = 'Checking…';
  const ctl = new AbortController();
  const timer = setTimeout(() => ctl.abort(), 8000);
  try {
    const r = await fetch(API, { headers: { Accept: 'application/vnd.github+json' }, signal: ctl.signal });
    if (!r.ok) throw new Error(`GitHub answered ${r.status}`);
    const j = await r.json();
    const tag = String(j.tag_name ?? '');
    if (!tag) throw new Error('no release found');
    store('gbx.update.last', JSON.stringify({ at: Date.now(), tag, url: j.html_url, date: j.published_at }));
    apply(tag, j.html_url, j.published_at ?? '', manual);
  } catch (e) {
    if (manual) update.status = `Could not reach GitHub (${e instanceof Error && e.name === 'AbortError' ? 'no answer' : String(e instanceof Error ? e.message : e)}). Check the internet connection, or look at ${RELEASES}`;
  } finally {
    clearTimeout(timer);
    update.checking = false;
  }
}

/** hide the notice until a version newer than this one comes out */
export function skipThisVersion() {
  store('gbx.update.skip', update.latest);
  update.available = false;
}

/** the installer for this computer when it is unambiguous, otherwise the release page */
export function downloadUrl(): string {
  const ua = navigator.userAgent;
  if (/Windows/i.test(ua)) return `https://github.com/${REPO}/releases/latest/download/GBX_windows_x64-setup.exe`;
  return update.url;
}

export async function openLink(url: string) {
  if (isDesktop) {
    try {
      const { openUrl } = await import('@tauri-apps/plugin-opener');
      await openUrl(url);
      return;
    } catch {
      /* fall back to the webview */
    }
  }
  window.open(url, '_blank', 'noopener');
}
