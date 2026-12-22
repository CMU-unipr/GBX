import { saveText } from './api';
import { app, currentRecord, notify } from './store.svelte';
import { rna, currentDe, libraryOf } from './samples.svelte';
import { pred } from './predict.svelte';
import { tracks } from './tracks.svelte';

const filename = (path: string) => path.split(/[\\/]/).pop() || path;

/** Portable settings/provenance record. The full determinant matrix and results have their own exports. */
export function buildSessionReport() {
  const genome = app.genome;
  if (!genome) return null;
  const record = currentRecord();
  const de = currentDe();
  return {
    format: 'GBX-session-report',
    schema: 1,
    createdAt: new Date().toISOString(),
    assembly: {
      filename: filename(genome.path || genome.name),
      format: genome.format,
      records: genome.records.map((r) => ({ name: r.name, accession: r.accession, length: r.length, circular: r.circular })),
      unsavedAnnotationEdits: app.edits,
    },
    view: record ? { contig: record.name, start: Math.floor(app.start) + 1, end: Math.ceil(app.end), coordinates: '1-based inclusive' } : null,
    quantification: {
      requestedLibrary: rna.library,
      minMapq: rna.minMapq,
      countMultimapping: rna.countMultimapping,
      coveragePerMillion: rna.normalize,
      displayUnit: rna.unit,
    },
    samples: rna.samples.map((sample) => ({
      file: filename(sample.path), name: sample.name, condition: sample.condition, batch: rna.useBatch ? sample.batch : null, status: sample.status,
      referenceRecordsMatched: sample.matchedRecords,
      bamReferencesExcluded: sample.unmatchedReferences,
      settings: sample.settings,
      resolvedLibrary: sample.result ? libraryOf(sample) : null,
      referenceAudit: sample.referenceAudit ?? [],
    })),
    differentialExpression: {
      requested: { reference: rna.deA, comparison: rna.deB, method: rna.deMethod, fdr: rna.fdr, test: rna.deTest, lfcThreshold: rna.lfcThreshold, batch: rna.useBatch },
      currentResult: de ? {
        reference: de.a, comparison: de.b, method: de.method, tested: de.tested,
        samplesReference: de.nA, samplesComparison: de.nB,
        rows: de.featureIds.length, filterThreshold: de.filterThreshold, note: de.note, outliers: de.outliers, residualDf: de.residualDf, otherConditions: de.others,
        sizeFactors: de.sizeFactors,
      } : null,
    },
    tracks: tracks.list.map((t) => ({
      name: t.name, file: filename(tracks.filePaths[t.id] ?? t.name),
      format: t.format, count: t.count, visible: !tracks.hidden.includes(t.id),
      persistence: tracks.filePaths[t.id] ? 'file' : 'session',
    })),
    storedEvidenceRows: pred.evidence.length,
    bookmarkCount: app.bookmarks.length,
    noteCount: app.notes.length,
  };
}

export async function exportSessionReport() {
  const report = buildSessionReport();
  if (!report) return;
  try {
    if (await saveText('GBX_session_report.json', JSON.stringify(report, null, 2) + '\n', 'json', 'GBX session report')) {
      notify('Session provenance exported');
    }
  } catch (e) {
    notify(`Could not export session provenance: ${e instanceof Error ? e.message : e}`, 'error');
  }
}
