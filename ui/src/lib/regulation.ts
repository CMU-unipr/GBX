import type { RecordInfo } from './types';

const REQUIRED_COLUMNS = 'contig\tcontig_length\tstart\tend\tstrand\tkind\tstatus\tlabel\tmethod\tsource';
export const EVIDENCE_COLUMNS = REQUIRED_COLUMNS + '\tfactor\tscore\tp_value\tq_value';
export const EVIDENCE_KINDS = ['TSS', 'TFBS', 'promoter', 'RBS', 'terminator', 'peak', 'other'] as const;
type Kind = (typeof EVIDENCE_KINDS)[number];

export interface RegulatoryEvidence {
  record: number;
  contig: string;
  contigLength: number;
  start: number;
  end: number;
  strand: '+' | '-' | '.';
  kind: Kind;
  status: 'candidate' | 'experimental';
  label: string;
  method: string;
  source: string;
  factor: string;
  score: number | null;
  pValue: number | null;
  qValue: number | null;
}

export function evidenceTsv(items: readonly RegulatoryEvidence[]): string {
  return EVIDENCE_COLUMNS + '\n' + items.map((item) => [
    item.contig, item.contigLength, item.start + 1, item.end, item.strand, item.kind,
    item.status, item.label, item.method, item.source, item.factor, item.score, item.pValue, item.qValue,
  ].join('\t')).join('\n') + (items.length ? '\n' : '');
}

export function parseRegulatoryEvidence(text: string, records: readonly RecordInfo[]): RegulatoryEvidence[] {
  const aliases = new Map<string, RecordInfo[]>();
  records.forEach((record) => {
    for (const alias of new Set([record.name, record.accession])) {
      if (!alias) continue;
      const matches = aliases.get(alias) ?? [];
      matches.push(record);
      aliases.set(alias, matches);
    }
  });

  const items: RegulatoryEvidence[] = [];
  const lines = text.replace(/^\uFEFF/, '').split(/\r?\n/);
  const header = lines.findIndex((line) => line.trim() && !line.trimStart().startsWith('#'));
  const extended = lines[header] === EVIDENCE_COLUMNS;
  if (!extended && lines[header] !== REQUIRED_COLUMNS) {
    throw new Error('Expected the regulatory evidence TSV header. Download the template for the required columns.');
  }
  for (let i = header + 1; i < lines.length; i++) {
    const line = lines[i];
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    const columns = line.split('\t');
    const invalid = (message: string): never => { throw new Error(`Line ${i + 1}: ${message}`); };
    if (columns.length !== (extended ? 14 : 10)) invalid('wrong number of tab-separated columns for this header');
    const [alias, lengthText, startText, endText, strand, kind, status, label, method, source,
      factor = '', scoreText = '', pText = '', qText = ''] = columns;
    const matches = aliases.get(alias);
    const record = matches?.length === 1 ? matches[0] : invalid(`unknown or ambiguous contig "${alias}"`);
    if (aliases.get(record.name)?.length !== 1) invalid(`the canonical name "${record.name}" is ambiguous`);
    const coordinates = [lengthText, startText, endText];
    if (!coordinates.every((value) => /^[1-9]\d*$/.test(value) && Number.isSafeInteger(Number(value)))) {
      invalid('length, start and end must be positive integers');
    }
    const [length, start, end] = coordinates.map(Number);
    if (length !== record.length) invalid(`length mismatch for ${alias} (expected ${record.length})`);
    if (end < start || end > length) invalid('coordinates are outside the contig or reversed');
    if (strand !== '+' && strand !== '-' && strand !== '.') invalid('strand must be +, - or .');
    if (!EVIDENCE_KINDS.some((value) => value === kind)) invalid(`unknown evidence kind "${kind}"`);
    if (status !== 'candidate' && status !== 'experimental') invalid('status must be candidate or experimental');
    if (kind === 'TSS' && (end !== start || strand === '.')) invalid('a TSS requires one base and a known strand');
    if (![label, method, source].every((value) => value.trim() && !/[\x00-\x1f]/.test(value))) {
      invalid('label, method and source are required and must be single-line text');
    }
    if (/[\x00-\x1f]/.test(factor)) invalid('factor must be single-line text');
    const numeric = (value: string, field: string, probability = false): number | null => {
      if (!value) return null;
      const parsed = Number(value);
      if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?$/.test(value) ||
          !Number.isFinite(parsed) || (probability && (parsed < 0 || parsed > 1))) {
        invalid(`${field} requires ${probability ? 'a value from 0 to 1' : 'a finite numeric value'}`);
      }
      return parsed;
    };
    items.push({
      record: record.index, contig: record.name, contigLength: length, start: start - 1, end,
      strand: strand as RegulatoryEvidence['strand'], kind: kind as Kind,
      status: status as RegulatoryEvidence['status'], label, method, source, factor,
      score: numeric(scoreText, 'score'), pValue: numeric(pText, 'p_value', true),
      qValue: numeric(qText, 'q_value', true),
    });
  }
  return items;
}

export function mergeRegulatoryEvidence(previous: readonly RegulatoryEvidence[], added: readonly RegulatoryEvidence[]): RegulatoryEvidence[] {
  const byRow = new Map<string, RegulatoryEvidence>();
  for (const item of [...previous, ...added]) byRow.set(JSON.stringify(item), item);
  return [...byRow.values()].sort((a, b) => a.record - b.record || a.start - b.start || a.end - b.end);
}

export function evidenceBed(items: readonly RegulatoryEvidence[]): string {
  return items.map((item) => [
    item.contig, item.start, item.end, `${item.kind} | ${item.label} | ${item.status} | ${item.source}`, 0, item.strand,
  ].join('\t')).join('\n') + (items.length ? '\n' : '');
}
