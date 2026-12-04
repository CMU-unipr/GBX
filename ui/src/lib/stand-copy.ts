export type StandLanguage = 'it' | 'en';

const lines = {
  it: {
    welcome: 'Rohan: «Volevo leggere il genoma. Chi ha nascosto l’indice?»',
    board: 'Rohan: «C’è un sospettato nel locus. Il batterio con la lente d’ingrandimento sostiene di essere qui per caso.»',
    noLeads: 'Il fascicolo è ancora vuoto. Il batterio detective ha già fatturato la consulenza.',
    notebookEmpty: 'Heaven’s Door ha aperto il fascicolo. Il batterio ha già chiamato l’avvocato.',
    noteSaved: 'Heaven’s Door ha archiviato la prova.',
    bookmarkSaved: 'Heaven’s Door ha messo il segnalibro. Rohan lo vuole indietro.',
    qc: 'Koichi: «Echoes, abbassa il rumore. I replicati lasciamoli parlare.»',
    regulation: 'Rohan: «Bel motivo. Adesso voglio vedere le prove.»',
    variants: 'Josuke: «Crazy Diamond ripara quasi tutto. Il VCF devi portarlo tu.»',
    mascotWelcome: 'Il batterio detective: «Ogni genoma nasconde un colpevole. Di solito è un operone che parla troppo.»',
    de: 'Il batterio detective: «Un campione solo è un testimone, non una prova. Portami i replicati e lascia giudicare l’FDR.»',
    novel: 'Il batterio detective: «Reads dove non c’è nessun gene? Qualcuno trascrive di nascosto. Prima di annotarlo, controlla tutti i replicati.»',
  },
  en: {
    welcome: 'Rohan: “I came to read the genome. Who hid the index?”',
    board: 'Rohan: “We have a suspect. The bacterium with the magnifying glass claims it was just passing through.”',
    noLeads: 'The case file is empty. The detective bacterium has already billed for the consultation.',
    notebookEmpty: 'Heaven’s Door opened the case file. The bacterium has already called its lawyer.',
    noteSaved: 'Heaven’s Door filed the evidence.',
    bookmarkSaved: 'Heaven’s Door marked the page. Rohan wants his bookmark back.',
    qc: 'Koichi: “Echoes, turn down the noise. Let the replicates do the talking.”',
    regulation: 'Rohan: “Nice motif. Now show me the evidence.”',
    variants: 'Josuke: “Crazy Diamond fixes almost anything. You still have to bring the VCF.”',
    mascotWelcome: 'The detective bacterium: “Every genome hides a culprit. Usually it is an operon that talks too much.”',
    de: 'The detective bacterium: “One sample is a witness, not evidence. Bring me replicates and let the FDR be the judge.”',
    novel: 'The detective bacterium: “Reads where no gene lives? Someone is transcribing in secret. Check every replicate before you annotate it.”',
  },
};

export function standLine(language: StandLanguage, id: keyof typeof lines.it): string {
  return lines[language === 'it' ? 'it' : 'en'][id];
}
