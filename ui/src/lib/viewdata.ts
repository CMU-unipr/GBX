// Fetching and caching of the data behind the locus view.

import { call } from './api';
import { codeById, frameMarks, type FrameMarks } from './seq';
import type { FeatureLite } from './types';

/** Sequence (and reading frames) are fetched only below this span. */
export const SEQ_MAX_SPAN = 250_000;

export interface GcData {
  record: number;
  start: number;
  end: number;
  gc: number[];
  skew: number[];
  mean: number;
}

export class ViewData {
  features: FeatureLite[] = [];
  truncated = false;
  private generation = 0;
  private fKey = '';
  private fRec = -1;
  private fStart = 0;
  private fEnd = 0;
  private fInflight = '';

  seq = '';
  seqStart = 0;
  private sRec = -1;
  private sKey = '';
  private sInflight = '';
  marks: FrameMarks | null = null;
  private marksCode = -1;

  gc: GcData | null = null;
  private gcTimer: ReturnType<typeof setTimeout> | undefined;
  private gcWanted = '';

  constructor(private onUpdate: () => void) {}

  reset() {
    this.generation++;
    this.features = [];
    this.truncated = false;
    this.fInflight = '';
    this.sInflight = '';
    this.gcWanted = '';
    clearTimeout(this.gcTimer);
    this.fRec = -1;
    this.fKey = '';
    this.seq = '';
    this.sRec = -1;
    this.sKey = '';
    this.marks = null;
    this.gc = null;
  }

  /** Make sure data covering [start, end) is loaded; calls onUpdate when new data arrives. */
  ensure(genomeId: number, version: number, record: number, recordLength: number, start: number, end: number, hasSequence: boolean, code: number, width: number, wantGc: boolean) {
    const span = end - start;
    const generation = this.generation;
    // ---- features ----
    const fk = `${genomeId}:${version}:${record}`;
    if (fk !== this.fKey || this.fRec !== record || start < this.fStart || end > this.fEnd) {
      const a = Math.max(0, Math.floor(start - span));
      const b = Math.min(recordLength, Math.ceil(end + span));
      const key = `${fk}:${a}:${b}`;
      if (this.fInflight !== key && !(this.fInflight.startsWith(fk + ':') && this.inflightCovers(this.fInflight, start, end))) {
        this.fInflight = key;
        call<{ features: FeatureLite[]; truncated: boolean }>('get_features', { genomeId, record, start: a, end: b })
          .then((r) => {
            if (this.generation !== generation || this.fInflight !== key) return;
            this.fInflight = '';
            this.features = r.features;
            this.truncated = r.truncated;
            this.fKey = fk;
            this.fRec = record;
            this.fStart = a;
            this.fEnd = b;
            this.onUpdate();
          })
          .catch(() => { if (this.generation === generation && this.fInflight === key) this.fInflight = ''; });
      }
    }
    // ---- sequence ----
    if (hasSequence && span <= SEQ_MAX_SPAN) {
      const sk = `${genomeId}:${record}`;
      const have = sk === this.sKey && start - 3 >= this.seqStart && end + 3 <= this.seqStart + this.seq.length;
      if (!have) {
        const a = Math.max(0, Math.floor(start - span / 2 - 6));
        const b = Math.min(recordLength, Math.ceil(end + span / 2 + 6));
        const key = `${sk}:${a}:${b}`;
        if (this.sInflight !== key) {
          this.sInflight = key;
          call<{ start: number; seq: string }>('get_sequence', { genomeId, record, start: a, end: b })
            .then((r) => {
              if (this.generation !== generation || this.sInflight !== key) return;
              this.sInflight = '';
              this.seq = r.seq;
              this.seqStart = r.start;
              this.sKey = sk;
              this.sRec = record;
              this.marks = frameMarks(r.seq, r.start, recordLength, codeById(code));
              this.marksCode = code;
              this.onUpdate();
            })
            .catch(() => { if (this.generation === generation && this.sInflight === key) this.sInflight = ''; });
        }
      } else if (this.marksCode !== code && this.seq) {
        this.marks = frameMarks(this.seq, this.seqStart, recordLength, codeById(code));
        this.marksCode = code;
      }
    }
    // ---- GC profile (debounced, exact view) ----
    if (hasSequence && wantGc) {
      const bins = Math.max(10, Math.min(Math.floor(width / 2), Math.floor(span / 8)));
      const a = Math.floor(start), b = Math.ceil(end);
      const key = `${genomeId}:${record}:${a}:${b}:${bins}`;
      if (key !== this.gcWanted) {
        this.gcWanted = key;
        clearTimeout(this.gcTimer);
        this.gcTimer = setTimeout(() => {
          call<{ gc: number[]; skew: number[]; mean: number }>('get_gc', { genomeId, record, start: a, end: b, bins })
            .then((r) => {
              if (this.generation !== generation || this.gcWanted !== key) return;
              this.gc = { record, start: a, end: b, ...r };
              this.onUpdate();
            })
            .catch(() => {});
        }, 40);
      }
    }
  }

  hasSequenceFor(record: number, start: number, end: number): boolean {
    return this.sRec === record && this.seq.length > 0 && start >= this.seqStart - 3 && end <= this.seqStart + this.seq.length + 3;
  }

  private inflightCovers(key: string, start: number, end: number): boolean {
    const parts = key.split(':');
    const a = Number(parts[parts.length - 2]);
    const b = Number(parts[parts.length - 1]);
    return start >= a && end <= b;
  }
}
