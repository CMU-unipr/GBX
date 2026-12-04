export const TRACK_PRESETS = [
  { id: 'browse', label: 'Browse', description: 'Gene annotations and GC content' },
  { id: 'sequence', label: 'Sequence', description: 'Bases, reading frames and sequence pane' },
  { id: 'coverage', label: 'RNA-seq', description: 'Coverage grouped by condition' },
  { id: 'regulation', label: 'Regulation', description: 'Predicted elements and locus context' },
] as const;

export type TrackPreset = (typeof TRACK_PRESETS)[number]['id'];

export interface TrackViewConfig {
  showGc: boolean;
  showGcSkew: boolean;
  showGcFrame: boolean;
  showFrames: boolean;
  showSequence: boolean;
  showSeqPane: boolean;
  showPredictions: boolean;
  groupTracks: boolean;
}

export function presetConfig(preset: TrackPreset): TrackViewConfig {
  return {
    showGc: preset === 'browse',
    showGcSkew: false,
    showGcFrame: false,
    showFrames: preset === 'sequence',
    showSequence: preset === 'sequence',
    showSeqPane: preset === 'sequence',
    showPredictions: preset === 'regulation',
    groupTracks: preset === 'coverage',
  };
}
