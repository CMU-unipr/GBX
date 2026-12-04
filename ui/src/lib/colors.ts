// Feature colours by type. Chosen to stay distinct for common colour-vision
// deficiencies and readable on both themes.

export interface KindStyle {
  fill: string;
  label: string;
}

const STYLES: Record<string, KindStyle> = {
  CDS: { fill: '#3E6DB5', label: 'CDS' },
  gene: { fill: '#7D8A9C', label: 'Gene' },
  mRNA: { fill: '#5B8FD9', label: 'mRNA' },
  exon: { fill: '#5B8FD9', label: 'Esone' },
  rRNA: { fill: '#C4462E', label: 'rRNA' },
  tRNA: { fill: '#D68A00', label: 'tRNA' },
  tmRNA: { fill: '#8B55C9', label: 'tmRNA' },
  ncRNA: { fill: '#8B55C9', label: 'ncRNA' },
  misc_RNA: { fill: '#8B55C9', label: 'misc_RNA' },
  regulatory: { fill: '#C23C80', label: 'Regolatoria' },
  misc_feature: { fill: '#2E8B6B', label: 'misc_feature' },
  repeat_region: { fill: '#9A6A3A', label: 'Ripetizione' },
  mobile_element: { fill: '#66762F', label: 'Elemento mobile' },
  rep_origin: { fill: '#B5542E', label: 'Origine di replicazione' },
  sig_peptide: { fill: '#2C9AA8', label: 'Peptide segnale' },
  mat_peptide: { fill: '#2C9AA8', label: 'Peptide maturo' },
  source: { fill: '#A0A8B3', label: 'Sorgente' },
};

const FALLBACK = '#6B7A8F';

export function kindStyle(kind: string): KindStyle {
  return STYLES[kind] ?? { fill: FALLBACK, label: kind };
}

export const BASE_COLORS: Record<string, string> = {
  A: '#2E9A55',
  C: '#2F6FC4',
  G: '#C98A00',
  T: '#C8432E',
  N: '#8A94A3',
};
