interface SheetSample {
  id: number;
  path: string;
  name: string;
  condition: string;
  /** batch, donor or pair (optional) */
  batch?: string;
}

export interface SampleSheetRow {
  id: number;
  file: string;
  name: string;
  condition: string;
  /** batch, donor or pair (optional) */
  batch?: string;
}

const basename = (path: string) => path.split(/[\\/]/).pop() || path;

export function sampleSheetJson(samples: readonly SheetSample[]): string {
  return JSON.stringify({
    format: 'GBX-sample-sheet',
    version: 1,
    samples: samples.map(({ path, name, condition, batch }) => ({ file: basename(path), name, condition, ...(batch ? { batch } : {}) })),
  }, null, 2) + '\n';
}

/** Validate the full sheet before applying any metadata changes. */
export function parseSampleSheet(text: string, samples: readonly SheetSample[]): SampleSheetRow[] {
  const bundle = JSON.parse(text);
  if (!bundle || bundle.format !== 'GBX-sample-sheet' || bundle.version !== 1 || !Array.isArray(bundle.samples)) {
    throw new Error('Choose a GBX sample sheet JSON.');
  }
  const byName = new Map<string, SheetSample[]>();
  for (const sample of samples) {
    const file = basename(sample.path);
    byName.set(file, [...(byName.get(file) ?? []), sample]);
  }
  const seen = new Set<string>();
  const result: SampleSheetRow[] = [];
  const label = (value: unknown) => typeof value === 'string' && value.trim() && !/[\u0000-\u001f]/.test(value);
  for (const [index, raw] of bundle.samples.entries()) {
    if (!raw || typeof raw.file !== 'string' || !label(raw.name) || !label(raw.condition)) {
      throw new Error(`Sample sheet row ${index + 1} needs a filename, name and condition.`);
    }
    if (raw.batch !== undefined && raw.batch !== '' && !label(raw.batch)) throw new Error(`Sample sheet row ${index + 1}: the batch must be a text.`);
    const matches = byName.get(raw.file) ?? [];
    if (!matches.length) throw new Error(`BAM not loaded: ${raw.file}.`);
    if (matches.length > 1 || seen.has(raw.file)) throw new Error(`Ambiguous or repeated BAM filename: ${raw.file}.`);
    seen.add(raw.file);
    result.push({ id: matches[0].id, file: raw.file, name: raw.name.trim(), condition: raw.condition.trim(), ...(raw.batch ? { batch: raw.batch.trim() } : {}) });
  }
  return result;
}
