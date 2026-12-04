export interface RecordInfo {
  index: number;
  name: string;
  accession: string;
  definition: string;
  organism: string;
  length: number;
  circular: boolean;
  hasSequence: boolean;
  featureCount: number;
}

export interface GenomeInfo {
  id: number;
  name: string;
  path: string;
  format: 'genbank' | 'embl' | 'fasta' | 'gff3';
  records: RecordInfo[];
  featureCount: number;
  totalLength: number;
  kinds: [string, number][];
  warnings: string[];
}

/** [start, end, strand] — 0-based half-open */
export type SpanTuple = [number, number, number];

export interface FeatureLite {
  id: number;
  record: number;
  kind: string;
  name: string;
  start: number;
  end: number;
  strand: number;
  spans?: SpanTuple[];
  pseudo?: boolean;
  hasChild?: boolean;
  partial5?: boolean;
  partial3?: boolean;
  wraps?: boolean;
  codonStart?: number;
  locusTag?: string;
  product?: string;
  gene?: string;
}

export interface FeatureDetail {
  feature: FeatureLite;
  recordName: string;
  location: string;
  qualifiers: [string, string][];
  length: number;
  nucleotides: string;
  nucleotidesTruncated: boolean;
  protein: string;
  proteinSource: '' | 'annotation' | 'computed';
  translationDiffers: boolean;
  translTable: number;
  hasRemote: boolean;
}

export interface SearchHit {
  feature: FeatureLite | null;
  record: number;
  recordName: string;
  recordLength: number;
  field: string;
  text: string;
  score: number;
}

export interface GotoResult {
  type: 'locus' | 'feature';
  record: number;
  start: number;
  end: number;
  featureId?: number;
}

export interface TableRow {
  id: number;
  record: number;
  kind: string;
  name: string;
  gene: string;
  locusTag: string;
  product: string;
  start: number;
  end: number;
  strand: number;
  length: number;
  pseudo?: boolean;
  hasChild?: boolean;
}
