# GBX 0.8.0 Morioh Edition

## Baseline

**GBX_0.8.0_Stand_Edition_per_Claude.zip**
SHA-256 **92549ec7d83a714a2909cd500a23f94b9106bcde574c7f51f983d319d3f08d7f**

Il pacchetto contiene i sorgenti completi. CHANGESET_MORIOH.tsv elenca
i cambiamenti di file con gli hash prima e dopo. morioh-source.patch
contiene il diff testuale relativo alla Stand Edition. Gli asset binari
sono incorporati nei sorgenti completi. La versione dichiarata resta
0.8.0. Morioh Edition identifica questa revisione del workspace.

## Funzioni e motivazioni

| Flusso | Intervento | Motivo |
|---|---|---|
| Ripresa del lavoro | **Overview / Morioh Case Board** riepiloga scansioni, tracce, evidenze, note follow-up e ultimi bookmark. Include collegamenti alle azioni e al salvataggio. | Riportare l'utente al lavoro in sospeso senza ricostruire il contesto da più pannelli. |
| Condizioni RNA-seq | **Samples → Sample sheet** esporta nomi base BAM, nomi visualizzati e condizioni in JSON. Valida l'intero file, mostra anteprima e ricalcola l'associazione prima di applicarlo. | Ridurre errori di rinomina campione per campione e rendere riusabili le etichette, con nomi BAM ambigui o mancanti esplicitamente rifiutati. |
| Notebook condiviso | **Share filtered JSON / Import notebook JSON** conserva testo multilinea, tag e date. Controlla la compatibilità di nomi, accession e lunghezze dei contig. ID duplicati vengono segnalati e un conflitto conserva la nota locale. **Visible window** limita la vista alle note che intersecano il range corrente. | Condividere note selezionate e recuperarle su un altro progetto senza perdere annotazioni locali. Il manifest non verifica l'identità di sequenza con checksum. |
| Accesso alle azioni | **Ctrl/⌘+K** con ricerca per pertinenza, alias italiani, accenti normalizzati, ultimi cinque comandi e feedback vocale per la selezione. **Copy locus coordinates** usa la selezione corrente o l'intervallo in vista e produce coordinate 1-based inclusive. | Ridurre il numero di clic e gli errori di coordinate quando si passa tra GBX, notebook e altri strumenti. |
| Navigazione | Il dettaglio mostra il caricamento e scarta risposte tardive. Anche la navigazione a coordinate invalida le risposte superate e rimuove il dettaglio precedente quando apre un intervallo. Il comando primer riapre il pannello del locus se esiste una selezione. | Evitare dettagli riferiti al locus precedente e accorciare l'accesso a strumenti già disponibili. |
| Campioni & DE | Il cambio gruppi passa per gli input correnti del DE. Se cambia solo il nome del campione, la visualizzazione dei size factor usa l'etichetta aggiornata. | Tenere distinte le etichette dal contenuto del confronto. |
| JoJo | Nuova illustrazione Case Board con Rohan, Heaven’s Door, Koichi, Echoes ACT 3 e il batterio detective. Nuove battute per avvio, segnalibri, note e stati vuoti. Dialoghi Italiano o English impostabili in **Settings → Appearance**. | Arricchire la modalità Manga. Si possono disattivare gag e immagini separatamente. Classic mantiene l'aspetto neutro. |

## Verifiche e limiti

I test Node/Python coprono round-trip e conflitti notebook, file campioni
ambigui e mancanti, ordinamento dei comandi, copia coordinate, risposte
tardive, progetti legacy, confronto loci e integrità del dataset demo.
I controlli statici verificano che gli asset siano leggibili e gli
script TS e i blocchi componenti risultino sintatticamente formati.
I test con API simulate non sostituiscono il collaudo grafico desktop.

In questo ambiente npm restituisce HTTP 403 durante il download.
Cargo non è installato e Chromium non ha l'eseguibile. Typecheck Svelte,
build Rust/Tauri e verifica visiva dalla GUI sono quindi ancora da
completare. Il prompt in root contiene i comandi e una checklist.
