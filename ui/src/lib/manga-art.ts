// Optional illustration pack for the Manga appearance.
//
// The pictures are NOT part of the public repository or of the installers:
// they portray characters owned by others. Put the files in
// ui/src/assets/manga/ (see LEGGIMI.txt there) to include them in a local
// build; without them Manga mode uses GBX's own detective-bacterium mascot.
const files = import.meta.glob('../assets/manga/*.{webp,png,jpg}', {
  eager: true,
  query: '?url',
  import: 'default',
}) as Record<string, string>;

export type ArtSlot = 'cover' | 'board' | 'notebook' | 'qc' | 'regulation' | 'variants';

const NAMES: Record<ArtSlot, string> = {
  cover: 'gbx-manga-cover',
  board: 'gbx-case-board',
  notebook: 'gbx-notebook',
  qc: 'gbx-echoes-qc',
  regulation: 'gbx-heavens-door-regulation',
  variants: 'gbx-crazy-diamond-variants',
};

/** URL of the pack picture for this slot, or null when the pack is not installed. */
export function mangaArt(slot: ArtSlot): string | null {
  const name = NAMES[slot];
  const key = Object.keys(files).find((k) => k.split('/').pop()?.replace(/\.(webp|png|jpg)$/, '') === name);
  return key ? files[key] : null;
}

export const hasArtPack = Object.keys(files).length > 0;
