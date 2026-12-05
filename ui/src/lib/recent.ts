// Recently opened genomes and projects (paths on this computer), for the welcome screen.
const KEY = 'gbx.recent';

export type Recent = { path: string; name: string; kind: 'genome' | 'project'; when: number };

export function loadRecent(): Recent[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? '[]');
    return Array.isArray(v) ? v.filter((r) => r && typeof r.path === 'string').slice(0, 8) : [];
  } catch {
    return [];
  }
}

export function addRecent(path: string, kind: Recent['kind']) {
  // only real paths (desktop app or dev server), not browser file names
  if (!/[\\/]/.test(path)) return;
  const name = path.split(/[\\/]/).pop() ?? path;
  const list = [{ path, name, kind, when: Date.now() }, ...loadRecent().filter((r) => r.path !== path)].slice(0, 8);
  try {
    localStorage.setItem(KEY, JSON.stringify(list));
  } catch {
    /* storage unavailable */
  }
}

export function forgetRecent(path: string) {
  try {
    localStorage.setItem(KEY, JSON.stringify(loadRecent().filter((r) => r.path !== path)));
  } catch {
    /* storage unavailable */
  }
}
