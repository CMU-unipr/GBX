# Locus

Un genome browser desktop moderno per Windows, macOS e Linux, pensato come alternativa ad Artemis per l'uso quotidiano. Non richiede Java né altri runtime: si installa con un doppio clic.

**Stato:** fasi 0, 1 e 2 del [piano di sviluppo](https://claude.ai/artifact/Nt9QcDQUeSHjFtbMN4WGbs): genoma, trascrittomica con i BAM, primer per qPCR e progetti. La prossima è il confronto statistico tra condizioni.

## Cosa fa oggi

- Apre **GenBank multi-record** per intero (tutti i contig, non solo il primo), EMBL, GFF3 (anche con `##FASTA`) e FASTA, anche compressi `.gz`.
- Elenco dei contig con lunghezza e numero di feature, filtro e ordinamento.
- Vista del locus con zoom fluido dal contig intero alla singola base: righello, contenuto GC, feature per filamento con frecce, introni/join, pseudogeni tratteggiati, feature che attraversano l'origine dei plasmidi circolari.
- **Vista a frame come in Artemis**: ogni CDS è disegnata anche sulla riga del suo frame di lettura (+1…−3), sopra la "barcode" dei codoni di stop e ATG, quindi gli ORF si leggono a colpo d'occhio e un frameshift (es. prfB) si vede come un salto di riga. Da vicino i frame mostrano gli amminoacidi, in grassetto quelli dentro una CDS; sotto i ~200 bp compaiono le basi dei due filamenti. Codice genetico selezionabile (11 di default).
- Etichette dei geni accanto alle frecce quando non ci stanno dentro; legenda dei colori; il pannello laterale si apre solo quando c'è qualcosa da mostrare, così la vista ha più spazio orizzontale.
- **Selezione di una regione** con Maiusc+trascina: lunghezza, GC, copia della sequenza o della complementare inversa, traduzione in uno dei 6 frame.
- Feature precedente e successiva con `[` e `]` o dai pulsanti nel pannello dettagli.
- **Ricerca istantanea** su gene, locus_tag, old_locus_tag, prodotto, protein_id, note, in tutti i contig; vai a posizione con `contig:1.000-2.000` o `1000..2000`.
- Pannello dettagli: tutti i qualifier, location, proteina (annotata o calcolata, con avviso se non coincidono), copia DNA o proteina in FASTA.
- Tabella delle feature filtrabile e ordinabile, esportazione CSV.
- Cronologia avanti/indietro, tema chiaro/scuro, trascina e rilascia dei file, apertura da riga di comando o con doppio clic (associazione file).

### Trascrittomica (BAM)

- **Campioni**: aggiungi BAM indicizzati (.bai o .csi), anche trascinandoli nella finestra; a ogni campione assegni nome e condizione (dedotta dal nome, es. `ctrl_1` → `ctrl`). Le sequenze del BAM sono associate al genoma per nome, accessione o lunghezza.
- **Copertura per campione** colorata per condizione, separata per filamento del trascritto nelle librerie stranded, normalizzata per profondità (per milione di read), scala condivisa tra i campioni con taglio dei picchi (rRNA) o logaritmica.
- **Read** di un campione a zoom alto (fino a 50 kb): colore per filamento del trascritto, mismatch colorati per base, delezioni, inserzioni, read multi-mapping attenuate.
- **Conteggi per gene** identici a featureCounts (verificati: 0 differenze su librerie non stranded, forward e reverse, single-end e paired-end). Il tipo di libreria è riconosciuto in automatico. Normalizzazioni CPM, TPM, RPKM; log2 fold change esplorativo tra due condizioni; esportazione della matrice grezza + foglio campioni per DESeq2/edgeR.
- **Controllo qualità**: read assegnate, ambigue, quota di rRNA, multi-mapping.
- **Pannello del gene**: espressione nei campioni raggruppata per condizione.

### Strumenti

- **Primer per qPCR** di un gene: Tm nearest-neighbour (SantaLucia 1998, stessi valori di Biopython), GC, G/C clamp, forcine, dimeri, ampliconi 70–200 bp; **specificità controllata sull'intero genoma** (siti di legame e ampliconi previsti). L'amplicone si vede nella vista.
- **Progetti** (`.locus`, `Ctrl/Cmd+S`): genoma, BAM, nomi, condizioni, impostazioni e posizione; se i file sono stati spostati insieme al progetto vengono ritrovati accanto a esso.

Scorciatoie: `Ctrl/Cmd+O` apri · `/` o `Ctrl+F` cerca · `←` `→` sposta (`Shift` per passi lunghi) · `+` `−` zoom · `0` contig intero · `[` `]` feature precedente/successiva · `Alt+←/→` cronologia · `Esc` deseleziona. Nella vista: trascina per spostarti, rotella per lo zoom, trascina sul righello per ingrandire una regione, Maiusc+trascina per selezionarla, doppio clic su una feature per centrarla.

## Struttura

```
crates/locus-core   motore in Rust: parser, indice, ricerca, traduzione, API
crates/locus-dev    server di sviluppo: la stessa interfaccia in un browser normale
src-tauri           app desktop (Tauri 2)
ui                  interfaccia (Svelte 5 + TypeScript, disegno su canvas)
scripts             generatore di GenBank sintetici per i test
testdata            file di prova
```

L'interfaccia parla con il motore tramite un solo comando (`api_call` in Tauri, `POST /api/<comando>` nel server di sviluppo), quindi tutto si può provare anche senza compilare l'app desktop.

## Sviluppo

Requisiti: [Rust](https://rustup.rs) stabile e Node.js 20 o superiore. Su Linux servono anche le librerie di sistema di Tauri (`libwebkit2gtk-4.1-dev` e simili).

```bash
npm install && npm --prefix ui install

# app desktop con ricarica automatica
npm run dev

# installer per il sistema corrente (in target/release/bundle/)
npm run build

# solo interfaccia nel browser, su http://127.0.0.1:7878
npm run web -- testdata/small_multi.gbk

# interfaccia nel browser con dei BAM già caricati
npm run web -- testdata/small_multi.gbk --bam testdata/rnaseq/ctrl_1.bam --bam testdata/rnaseq/stress_1.bam

# test del motore (inclusi i conteggi attesi di featureCounts)
cargo test -p locus-core

# confronto diretto con featureCounts (serve Subread installato)
python3 scripts/validate_counts.py genoma.gbk cartella_out campione1.bam campione2.bam [--paired]

# dati RNA-seq simulati per prove
python3 scripts/simulate_rnaseq.py genoma.gbk cartella_out --samples ctrl:3,stress:3 [--paired]
cargo run --release -p locus-core --example bench -- percorso/genoma.gbk
```

## Installer per Windows e macOS

Il workflow `.github/workflows/release.yml` compila su GitHub gli installer per Windows (.msi, .exe), macOS Apple Silicon e Intel (.dmg) e Linux (.AppImage, .deb), e li allega a una release in bozza. Si avvia creando un tag (`git tag v0.1.0 && git push --tags`) o dalla scheda *Actions*.

Le build non sono firmate: al primo avvio macOS e Windows mostrano un avviso. Su macOS: clic destro sull'app → *Apri*. Su Windows: *Ulteriori informazioni* → *Esegui comunque*.

## Licenza

MIT
