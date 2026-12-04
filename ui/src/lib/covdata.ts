// Fetching and caching coverage and reads for the visible window.

import { call } from './api';

export interface CovBins {
  key: string;
  record: number;
  start: number;
  end: number;
  forward: number[];
  reverse: number[];
}

export interface ReadView {
  s: number;
  e: number;
  st: number;
  mq: number;
  b: [number, number][];
  mm?: [number, string][];
  del?: [number, number][];
  ins?: number[];
  multi?: boolean;
  r2?: boolean;
}

export const READS_MAX_SPAN = 50_000;

export class CoverageData {
  cov = new Map<number, CovBins>();
  private wanted = new Map<number, string>();
  reads: { key: string; sample: number; record: number; start: number; end: number; list: ReadView[]; total: number } | null = null;
  private readsWanted = '';
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(private onUpdate: () => void) {}

  reset() {
    this.cov.clear();
    this.wanted.clear();
    this.reads = null;
    this.readsWanted = '';
  }

  ensure(sampleIds: number[], version: number, record: number, start: number, end: number, width: number, expanded: number | null) {
    clearTimeout(this.timer);
    // small delay so a drag or wheel burst asks once
    this.timer = setTimeout(() => this.fetch(sampleIds, version, record, start, end, width, expanded), 25);
  }

  private fetch(sampleIds: number[], version: number, record: number, start: number, end: number, width: number, expanded: number | null) {
    const span = end - start;
    // fetch a bit wider than the view so small pans reuse the data
    const a = Math.max(0, Math.floor(start - span * 0.25));
    const b = Math.ceil(end + span * 0.25);
    const bins = Math.max(50, Math.min(4000, Math.round((width * 1.5) / 2)));
    for (const id of sampleIds) {
      const have = this.cov.get(id);
      const fresh = have && have.record === record && have.start <= start && have.end >= end && have.key.endsWith(`:${version}`) && (have.end - have.start) / span < 2.2;
      if (fresh) continue;
      const key = `${id}:${record}:${a}:${b}:${bins}:${version}`;
      if (this.wanted.get(id) === key) continue;
      this.wanted.set(id, key);
      call<{ forward: number[]; reverse: number[] }>('get_coverage', { sampleId: id, record, start: a, end: b, bins })
        .then((r) => {
          if (this.wanted.get(id) !== key) return;
          this.cov.set(id, { key, record, start: a, end: b, forward: r.forward, reverse: r.reverse });
          this.onUpdate();
        })
        .catch(() => {});
    }
    for (const id of [...this.cov.keys()]) if (!sampleIds.includes(id)) this.cov.delete(id);
    // reads of the expanded sample
    if (expanded !== null && span <= READS_MAX_SPAN) {
      const r = this.reads;
      if (r && r.sample === expanded && r.record === record && r.start <= start && r.end >= end && r.key.endsWith(`:${version}`)) return;
      const ra = Math.max(0, Math.floor(start - span * 0.3));
      const rb = Math.ceil(end + span * 0.3);
      if (rb - ra > READS_MAX_SPAN) return;
      const key = `${expanded}:${record}:${ra}:${rb}:${version}`;
      if (this.readsWanted === key) return;
      this.readsWanted = key;
      call<{ reads: ReadView[]; total: number }>('get_reads', { sampleId: expanded, record, start: ra, end: rb, limit: 6000 })
        .then((res) => {
          if (this.readsWanted !== key) return;
          this.reads = { key, sample: expanded, record, start: ra, end: rb, list: res.reads, total: res.total };
          this.onUpdate();
        })
        .catch(() => {});
    } else if (expanded === null) {
      this.reads = null;
    }
  }
}
