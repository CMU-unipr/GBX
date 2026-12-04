import type { Bookmark } from './bookmarks';
import type { FeatureLite } from './types';

export interface LocusBlock {
  id: number;
  name: string;
  kind: string;
  strand: number;
  left: number;
  width: number;
}

export function locusBlocks(features: readonly FeatureLite[], window: Bookmark, scale: number): LocusBlock[] {
  return features.filter((feature) => feature.kind !== 'source' && !(feature.kind === 'gene' && feature.hasChild))
    .flatMap((feature) => (feature.spans?.length ? feature.spans : [[feature.start, feature.end, feature.strand]])
      .flatMap(([start, end, strand]) => {
        const a = Math.max(start, window.start);
        const b = Math.min(end, window.end);
        if (b <= a) return [];
        return [{
          id: feature.id, name: feature.locusTag || feature.name || feature.kind, kind: feature.kind,
          strand, left: (a - window.start) / scale * 100, width: (b - a) / scale * 100,
        }];
      }));
}

export function locusComparisonTsv(windows: readonly Bookmark[], features: readonly FeatureLite[][]): string {
  const clean = (value: string | number) => String(value).replace(/[\t\r\n]/g, ' ');
  const header = 'locus\tcontig\twindow_start\twindow_end\tfeature_id\tfeature_start\tfeature_end\tstrand\tkind\tname';
  const lines = windows.flatMap((window, i) => {
    const rows = features[i].filter((feature) => feature.kind !== 'source');
    const prefix = [window.label, window.record, window.start + 1, window.end];
    if (!rows.length) return [[...prefix, '', '', '', '', '', ''].map(clean).join('\t')];
    return rows.map((f) => [...prefix, f.id, f.start + 1, f.end, f.strand > 0 ? '+' : f.strand < 0 ? '-' : '.', f.kind,
      f.locusTag || f.name].map(clean).join('\t'));
  });
  return [header, ...lines].join('\n') + '\n';
}
