import { readBookmarks, type Bookmark } from './bookmarks';
import type { RecordInfo } from './types';

export const NOTE_STATUS = ['candidate', 'reviewed', 'follow-up'] as const;
export type NoteStatus = (typeof NOTE_STATUS)[number];

export interface NoteDraft {
  editing: string | null;
  locus: Bookmark;
  label: string;
  body: string;
  tags: string;
  status: NoteStatus;
}

export interface LocusNote {
  id: string;
  locus: Bookmark;
  text: string;
  tags: string[];
  status: NoteStatus;
  createdAt: string;
  updatedAt: string;
}

export function noteTags(value: string): string[] {
  return [...new Set(value.split(',').map((tag) => tag.trim().toLowerCase()).filter(Boolean))];
}

export function readNotes(input: unknown, records: readonly RecordInfo[]): LocusNote[] {
  if (!Array.isArray(input)) return [];
  const notes: LocusNote[] = [];
  const seen = new Set<string>();
  for (const raw of input) {
    if (!raw || typeof raw !== 'object') continue;
    const { id, locus, text, tags, status, createdAt, updatedAt } = raw;
    const [window] = readBookmarks([locus], records);
    if (!window || typeof id !== 'string' || !id || seen.has(id) || typeof text !== 'string' || !text.trim() ||
        !NOTE_STATUS.some((item) => item === status) ||
        typeof createdAt !== 'string' || !Number.isFinite(Date.parse(createdAt)) ||
        typeof updatedAt !== 'string' || !Number.isFinite(Date.parse(updatedAt))) continue;
    const cleanTags = Array.isArray(tags)
      ? [...new Set(tags.filter((tag): tag is string => typeof tag === 'string').map((tag) => tag.trim().toLowerCase()).filter(Boolean))]
      : [];
    seen.add(id);
    notes.push({ id, locus: window, text, tags: cleanTags, status, createdAt, updatedAt });
  }
  return notes;
}

export function findNotes(notes: readonly LocusNote[], filter: string, status: NoteStatus | ''): LocusNote[] {
  const tokens = filter.trim().toLowerCase().split(/\s+/).filter(Boolean);
  return notes.filter((note) => {
    const target = [note.locus.label, note.locus.record, note.text, ...note.tags].join(' ').toLowerCase();
    return (!status || note.status === status) && tokens.every((token) => target.includes(token));
  }).sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt));
}

export function notebookTsv(notes: readonly LocusNote[]): string {
  const field = (value: string | number) => {
    const text = String(value).replace(/[\r\n\t]/g, ' ');
    return typeof value === 'string' && /^[\s]*[=+@\-]/.test(text) ? "'" + text : text;
  };
  return ['id\tlabel\tcontig\tcontig_length\tstart\tend\tstatus\ttags\tnote\tcreated_at\tupdated_at',
    ...notes.map((n) => [n.id, n.locus.label, n.locus.record, n.locus.recordLength, n.locus.start + 1, n.locus.end,
      n.status, n.tags.join(', '), n.text, n.createdAt, n.updatedAt].map(field).join('\t')),
  ].join('\n') + '\n';
}

function assemblyRecords(records: readonly RecordInfo[]) {
  return records.map(({ name, length, accession }) => [name, length, accession] as const)
    .sort((a, b) => {
      const x = JSON.stringify(a), y = JSON.stringify(b);
      return x < y ? -1 : x > y ? 1 : 0;
    });
}

export function notebookJson(notes: readonly LocusNote[], records: readonly RecordInfo[]): string {
  return JSON.stringify({ format: 'GBX-locus-notebook', version: 1, records: assemblyRecords(records), notes }, null, 2) + '\n';
}

/** Keep existing notes on ID collisions. A compatible manifest is required before importing. */
export function importNotebook(
  text: string, records: readonly RecordInfo[], existing: readonly LocusNote[],
): { added: LocusNote[]; duplicates: number; conflicts: number; invalid: number } {
  const bundle = JSON.parse(text);
  if (!bundle || bundle.format !== 'GBX-locus-notebook' || bundle.version !== 1 || !Array.isArray(bundle.records) || !Array.isArray(bundle.notes)) {
    throw new Error('Choose a notebook JSON exported by GBX.');
  }
  if (JSON.stringify(bundle.records) !== JSON.stringify(assemblyRecords(records))) {
    throw new Error('The notebook reference names, accessions or lengths differ from the open assembly.');
  }
  const known = new Map(existing.map((note) => [note.id, note]));
  const added: LocusNote[] = [];
  let duplicates = 0, conflicts = 0, invalid = 0;
  for (const raw of bundle.notes) {
    const [note] = readNotes([raw], records);
    if (!note) { invalid++; continue; }
    const before = known.get(note.id);
    if (before) {
      // Normalize legacy notes before comparing field order and tags.
      const [normalized] = readNotes([before], records);
      if (JSON.stringify(normalized) === JSON.stringify(note)) duplicates++;
      else conflicts++;
      continue;
    }
    known.set(note.id, note);
    added.push(note);
  }
  return { added, duplicates, conflicts, invalid };
}
