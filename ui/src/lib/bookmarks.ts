import type { RecordInfo } from './types';

export interface Bookmark {
  label: string;
  record: string;
  recordLength: number;
  start: number;
  end: number;
}

export function makeBookmark(label: string, record: RecordInfo, start: number, end: number): Bookmark | null {
  label = label.trim();
  if (!label || !Number.isFinite(start) || !Number.isFinite(end)) return null;
  start = Math.max(0, Math.floor(start));
  end = Math.min(record.length, Math.ceil(end));
  if (start >= end) return null;
  return { label, record: record.name, recordLength: record.length, start, end };
}

export function bookmarkRecord(bookmark: Bookmark, records: readonly RecordInfo[]): number {
  const matching = records.filter((r) => r.name === bookmark.record);
  return matching.length === 1 && matching[0].length === bookmark.recordLength ? matching[0].index : -1;
}

export function readBookmarks(value: unknown, records: readonly RecordInfo[]): Bookmark[] {
  if (!Array.isArray(value)) return [];
  const result: Bookmark[] = [];
  for (const raw of value) {
    if (!raw || typeof raw !== 'object') continue;
    const { label, record, recordLength, start, end } = raw;
    if (typeof label !== 'string' || !label.trim() || typeof record !== 'string' ||
        !Number.isSafeInteger(recordLength) || !Number.isSafeInteger(start) ||
        !Number.isSafeInteger(end) || start < 0 || end <= start || end > recordLength) continue;
    const item = { label: label.trim(), record, recordLength, start, end };
    if (bookmarkRecord(item, records) >= 0) result.push(item);
  }
  return result;
}

export function locusCoordinates(record: RecordInfo, start: number, end: number): string | null {
  const locus = makeBookmark('Current locus', record, start, end);
  return locus ? `${locus.record}:${locus.start + 1}-${locus.end}` : null;
}
