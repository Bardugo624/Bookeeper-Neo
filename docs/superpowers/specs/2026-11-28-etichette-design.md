# Le etichette (fase 12) — design

Data: 2026-11-28. Stato: brief approvato dal proprietario («confermo, fai run di implementazione dopo la 11»), con il piano in `docs/forge/fase-12/`.

Questo documento disegna le schermate e fissa le scelte tecniche delle etichette in app: per i libri (sul dorso) e per i ripiani (sul bordo).

- Gli stati disegnati sono in `docs/superpowers/specs/2026-11-28-etichette/`.
- Il brief della superficie, con il contratto della direzione, è in `apps/desktop/.impeccable/surfaces/src-modules-labels-labelspage-tsx.md`.
- Le etichette di oggi (48 × 25 mm, Helvetica, il codice con la posizione) sono descritte in `crates/bookeeper-core/src/labels.rs`; questa fase le sostituisce.

## Decisioni del proprietario

- **Scopo:** scansiona e agisci; catalogo fisico; ripiani e mobili.
- **Dove:** sul dorso del libro e sul bordo del ripiano.
- **Stampa:** fogli A4 adesivi, con la stampante di casa.
- **Fogli:** «Proponimi tu». La proposta è sotto, in «Formati».
- **Etichette vecchie:** poche o nessuna. Non serve leggerle.
- **Struttura:** «A · Coda da etichettare», scelta fra tre schizzi: coda da etichettare, stampa rapida e dal mobile allo scaffale.
- **Grande sul dorso:** la collocazione, «12 · 3» (mobile · ripiano).

## Obiettivi

1. Sapere sempre quali etichette mancano o sono vecchie: libri nuovi, libri spostati dopo la stampa, ripiani nuovi.
2. Stampare senza sprecare caselle: a foglio pieno, o dalla prima casella libera di un foglio già usato.
3. Col telefono, un'etichetta letta apre il libro, oppure apre il ripiano e permette di riempirlo.
4. A occhio, la collocazione grande dice dove rimettere il libro.
5. Il PDF esce uguale da ogni stampante di casa: Inter incorporato, misure esatte, una calibrazione per computer.

## Non obiettivi

- Stampanti a rotolo (Dymo, Brother QL) e stampa diretta senza PDF.
- Ex libris, colori, loghi o immagini sulle etichette.
- Stampare dal telefono.
- Leggere le etichette vecchie con il codice a 12 cifre.
- Disegnare formati propri: i formati sono tre, fissi.

## Cosa sarebbe un fallimento anche se funziona

- **Un'etichetta che mente:** la collocazione stampata non è più quella vera, e la coda non lo dice.
- **Caselle sprecate:** l'app costringe a ricominciare da un foglio nuovo.
- **La coda che si svuota da sola:** creare il PDF non vuol dire averlo stampato. Solo «Sì, sono stampate» toglie le righe.
- **Un PDF che la stampante rimpicciolisce** senza che l'app lo abbia detto («Stampa al 100%»).
- **Un codice che il telefono non legge** perché è troppo fitto per la sua casella.

## Come si usa

### La coda (`01-coda.png`)

«Etichette» è una voce della barra laterale, fra Scaffali e Prestiti, con il conteggio (`labels.nav`). La vede solo chi può modificare la libreria.

- **Intestazione:** «Etichette», sotto «23 da stampare · ultima stampa il 14 novembre». A destra «Calibra la stampante» e il menu.
- **Filtro:** «Mobile: Tutti», oppure un mobile solo.
- **Tre gruppi, in quest'ordine:**
  - «Senza etichetta»: i libri che non hanno mai avuto un'etichetta;
  - «Spostati dopo la stampa»: la collocazione stampata non è più quella di oggi. La riga mostra la vecchia barrata, una freccia ambra e la nuova;
  - «Ripiani nuovi»: i ripiani di cui non c'è l'etichetta.
- **Ordine:** di scaffale (mobile, ripiano, posto); i libri non collocati in fondo, per titolo.
- **Ogni gruppo:** intestazione in maiuscoletto con la casella a tre stati e il numero; si apre con «Altri 12».
- **Ogni riga, alta 46 px:**
  - la casella;
  - titolo e autore;
  - la collocazione in grassetto tabellare;
  - «N. 412», oppure «nuovo numero» se il libro non ha ancora il numero d'inventario.
- **All'apertura** tutto è spuntato.
- **La coda lascia fuori** i libri in formato e-book e audiolibro.

### La barra del foglio (`01-coda.png`, `05-primo-uso.png`)

Sta sospesa in fondo, sopra la lista. È il momento chiave della pagina.

- **Formato:** Dorso, Striscia o Grande (vedi «Formati»). Si ricorda per computer.
- **Il misuratore**, a tre tratti:
  - le caselle già usate del foglio avviato, tratteggiate;
  - quelle di questa stampa, in verde;
  - quelle libere, incassate.
- **Sopra il misuratore:** «22 etichette, dalla casella 25» e «46 di 65 caselle».
- **Sotto:** la legenda e «Ne mancano 19 per finire il foglio».
- **Con più fogli:** «319 etichette, 5 fogli» e «ultimo foglio 59 di 65»; il misuratore mostra l'ultimo foglio.
- **Il bottone primario** è «Anteprima».

Il misuratore segue le spunte: la larghezza cambia in `--bk-dur` `--bk-ease`, e con il movimento ridotto cambia di colpo.

### L'anteprima (`02-anteprima.png`)

Una finestra grande. A sinistra il foglio vero: la prima pagina del PDF, disegnata da pdf.js. Sopra il PDF l'app disegna le caselle:

- le caselle prima della prima libera, tratteggiate («già usate»);
- la prima libera, con un contorno verde e «Si comincia da qui».

Toccando una casella del foglio, la prima libera diventa quella e il PDF si rifà. A destra:

- **«Foglio 1 di 2 · Dorso 38 × 21 mm»**, con le frecce se i fogli sono più di uno.
- **«Prima casella libera»**, con un selettore − 25 +. Sotto: «Tocca sul foglio la prima casella ancora libera di quello che hai in mano. Le 24 prima restano vuote.»
- **«Sul foglio»:** «22 etichette di questa stampa · 25 – 46», «Restano libere · 19».
- **«Disegna i bordi delle caselle»**, per una prova su carta normale.
- **La nota:** «Stampa al 100%, senza «Adatta alla pagina». Se le etichette escono spostate, calibra la stampante.»
- **I bottoni:** «Annulla» e «Crea il PDF».

«Crea il PDF» dà ai libri senza numero il loro numero d'inventario e salva il file con la finestra del sistema («etichette-2026-11-28.pdf»). Se la finestra di salvataggio viene annullata, l'anteprima resta aperta.

### «Le hai stampate?» (`03-stampate.png`)

Dopo il salvataggio la barra del foglio cambia: «Le hai stampate?», e sotto «Salvato «etichette-2026-11-28.pdf» · 22 etichette, caselle 25–46. Quelle stampate escono dalla coda.»

- **«Sì, sono stampate»:**
  - l'app registra la stampa;
  - le righe escono dalla coda in `--bk-dur-fast`;
  - il conteggio della barra laterale scende;
  - la prossima casella libera del formato avanza (qui: 47).
- **«Non ancora»:** non cambia niente; la barra torna al misuratore.

### Le etichette (`04-etichette.png`)

Nero su bianco, Inter incorporato nel PDF. A sinistra il codice Data Matrix, a destra il testo.

- **Libro:**
  - la collocazione «12 · 3», grande;
  - sotto «N. 412»;
  - sotto il titolo, piccolo, su una riga.
- **Ripiano:**
  - la collocazione «12 · 3», grande;
  - poi il nome del mobile e «ripiano 3».
- **Libro non collocato:**
  - «N. 412» va in grande;
  - sotto il titolo.
- **Striscia:** sta su due righe. Sulla prima la collocazione e «N. 412»; sulla seconda il titolo, oppure per un ripiano «Libreria grande · ripiano 3».

### Primo uso (`05-primo-uso.png`)

Se non c'è ancora nessuna stampa, sopra la coda compare «Un mobile alla volta»: «Le etichette escono nell'ordine dei libri sui ripiani, da sinistra a destra: così le attacchi camminando lungo il mobile. Scegli da quale cominciare.»

- **Le schede dei mobili:** nome, stanza e ripiani; «312 libri · 5 fogli».
- **Il resto:** i mobili oltre il terzo si raccolgono in «Altri 9 mobili».
- **Toccare un mobile:** è come sceglierlo nel filtro.
- **Nella coda filtrata per mobile**, l'etichetta di ogni ripiano viene prima dei suoi libri.

### Coda vuota (`06-vuota.png`)

- **Il messaggio:** «Tutte le etichette sono a posto», poi «I libri nuovi, quelli spostati e i ripiani nuovi compariranno qui. Per rifare un'etichetta rovinata, apri il libro e scegli «Ristampa l'etichetta».»
- **Lo stato del foglio:** se c'è un foglio avviato, sotto c'è una riga con il foglio in miniatura, per esempio «Sul foglio avviato Dorso · 38 × 21 mm restano 19 caselle: la prossima stampa parte dalla 47.»

### Libri scelti a mano

Da Libri si possono ancora stampare le etichette di libri qualsiasi:

- la barra della selezione ha «Etichette»;
- il menu del libro ha «Ristampa l'etichetta».

Tutte e due aprono la pagina Etichette con quei libri soli. In cima c'è «Scelti da Libri · 3», con ✕ per tornare alla coda. Il resto è uguale.

### Calibrare (`07-calibra.png`)

Una finestra con tre passi:

1. Stampa la pagina di prova su un foglio normale, al 100% («Crea la pagina di prova»).
2. Appoggiala su un foglio di etichette e guardala in controluce. Le cornici tratteggiate devono cadere sulle etichette.
3. Se sono spostate, correggi:
   - «In orizzontale» (+ sposta a destra) e «In verticale» (+ sposta in basso);
   - da −5 a +5 mm, a passi di 0,5 mm.

La correzione vale per quel computer e per tutti i formati. Ha «Azzera», «Annulla» e «Salva».

### Sul telefono (`08-telefono.png`)

La scansione legge anche i Data Matrix.

- **L'etichetta di un libro:** apre la pagina del libro.
- **L'etichetta di un ripiano:** apre un foglio con:
  - «Ripiano», «12 · 3», «Libreria grande, ripiano 3», «Soggiorno · 23 libri»;
  - «Riempi questo ripiano», che parte da quel ripiano senza sceglierlo;
  - «Vedi i libri».

  Gli ospiti non vedono «Riempi questo ripiano».
- **Mentre riempi un ripiano:**
  - l'etichetta di un libro lo mette lì, come il suo ISBN;
  - se era altrove la conferma lo dice: «Il nome della rosa · 9 · 1 → 12 · 3 · l'etichetta va rifatta»;
  - l'etichetta di un altro ripiano dice «È l'etichetta di un ripiano: finisci prima questo.»
- **Senza rete:** «Serve la rete per leggere le etichette.»

### Server di una versione precedente

Se il server non conosce le etichette nuove (404), la pagina dice «Il server è a una versione precedente: aggiornalo per stampare le etichette.»

### Accessibilità

- **Righe:** le caselle hanno il nome del libro («Seleziona Lessico famigliare»). Le caselle dei gruppi sono a tre stati (`aria-checked="mixed"`).
- **Il misuratore:** è un `meter` con il testo che si legge («46 di 65 caselle»). La legenda non dipende solo dal colore.
- **Le caselle del foglio nell'anteprima:**
  - sono bottoni con il numero («Casella 25: si comincia da qui»);
  - si scelgono anche con il selettore e con le frecce;
  - il PDF disegnato ha un testo alternativo.
- **Contrasto:** la freccia ambra dei libri spostati non è l'unico segno; c'è anche la collocazione vecchia barrata. Tutto rispetta il 4,5:1 nei due temi.

## Come è fatto

### Formati

I formati stanno nel nucleo come dati. Tutti su A4, 210 × 297 mm, misure in mm.

| id | etichetta | griglia | per foglio | margine sinistro | margine alto | passo orizzontale | passo verticale | come |
|---|---|---|---|---|---|---|---|---|
| `dorso` | 38,1 × 21,2 | 5 × 13 | 65 | 4,75 | 10,7 | 40,6 | 21,2 | Avery L7651, Herma 4608 |
| `striscia` | 46 × 11,1 | 4 × 21 | 84 | 5,95 | 15,95 | 50,7 | 12,7 | Avery L7656 |
| `grande` | 48 × 25 | 4 × 11 | 44 | 9 | 11 | 48 | 25 | il formato di oggi |

Le misure di `dorso` vengono dalla scheda di OnlineLabels EU30019; quelle di `striscia` dalla scheda Label Planet LP84/46.

### I codici

Il codice dice *cosa* è, mai *dove* sta.

- **Libro:** `BK:` e il numero d'inventario (`progressive_number`), senza zeri davanti, per esempio `BK:412`.
- **Ripiano:** `SH:`, il codice del mobile (`shelves.label_code`), un punto e il ripiano contato da 1, per esempio `SH:12.3`.

Data Matrix quadrato (12 × 12 per `BK:412`). Un modulo di margine dentro la casella del codice: 9 mm sul dorso, 8,4 mm sulla striscia, 12 mm sul grande.

### Il PDF

- **Chi lo fa:** il nucleo (`crates/bookeeper-core`) con `krilla` 0.8 (`default-features = false, features = ["simple-text"]`). Inter 4.1 Regular, SemiBold e Bold sono incorporati e ridotti ai caratteri usati.
- **Il risultato:** è deterministico. Su un foglio di 65 etichette pesa circa 93 KB (prova del 28 novembre).
- **Le misure del testo:** vengono da `ttf-parser`.
  - La collocazione si rimpicciolisce finché entra.
  - Il titolo si tronca con «…».
- **I font:** stanno in `crates/bookeeper-core/assets/fonts/` con la licenza OFL.

### I dati

Una migrazione `0007_label_prints.sql`:

- **`book_label_prints`:**
  - una riga per libro, con il codice del mobile e il ripiano **stampati** (vuoti se il libro non era collocato) e la data;
  - un libro è «spostato» quando quello stampato è diverso dalla collocazione di oggi;
  - il confronto è sul testo dell'etichetta, non sugli id: se un mobile nuovo riprende il codice 12, «12 · 3» resta vero.
- **`row_label_prints`:** una riga per ripiano stampato (mobile e ripiano); se ne va con il mobile.
- **Il backup:** comprende le due tabelle. Un backup fatto prima di questa versione si ripristina con le tabelle vuote.

### Il numero d'inventario

Il server lo assegna quando si crea il PDF vero: il massimo della libreria più uno, nell'ordine delle etichette, dentro una transazione. L'anteprima mostra gli stessi numeri senza salvarli.

### L'API

- `GET /api/v1/labels/queue`: la coda.
- `GET /api/v1/labels/count`: il conteggio per la barra laterale.
- `POST /api/v1/labels/books`: le righe per dei libri scelti a mano.
- `POST /api/v1/labels/sheet`: il PDF, in modo `preview`, `print` o `test`.
- `POST /api/v1/labels/printed`: «Sì, sono stampate».
- `GET /api/v1/labels/resolve?code=`: per il telefono.
- `POST /api/v1/labels/pdf`: il vecchio indirizzo resta e disegna il formato `grande`.

I dettagli sono nel contratto del piano.

### Sul computer

- **Il modulo:** `apps/desktop/src/modules/labels/` diventa una pagina con la sua voce nella barra laterale. Il dialogo di oggi (`LabelsDialog`) se ne va.
- **L'anteprima:** usa il pdf.js già presente nel pacchetto del lettore, servito sotto `/reader/foliate-js/vendor/pdfjs/`.
- **Le preferenze del computer** stanno in `localStorage` (`bookeeper.labels.device`): il formato, la prossima casella libera per ogni formato e la calibrazione.

### Sul telefono

- **Il lettore di codici:** impara il formato `data_matrix`, con BarcodeDetector e con zxing.
- **Il riconoscimento:** il telefono riconosce la forma dei codici e chiede al server cosa sono.

## Scelte mie, da controllare

- **Tre formati e non uno.** «Striscia» serve per i dorsi sottili e per i bordi dei ripiani; «Grande» tiene il formato di oggi per chi ha già i fogli.
- **Il formato non dipende dal gruppo.** Dorso e striscia funzionano per libri e ripiani. Per mettere i ripiani sulla striscia e i libri sul dorso si fanno due stampe.
- **Il numero d'inventario si assegna alla stampa,** non quando il libro entra in libreria: i libri aggiunti dal telefono oggi non hanno numero.
- **La conferma «Le hai stampate?»** è una domanda in più, ma è l'unico modo di sapere che la stampa è avvenuta davvero.
- **La sezione è solo per chi può modificare la libreria.** Il vecchio indirizzo dell'API resta aperto agli ospiti come oggi.

## Lasciato al costruttore

- Le misure fini delle righe di testo dentro l'etichetta, entro i limiti del contratto.
- L'animazione delle righe che escono dalla coda, entro `--bk-dur-fast` e il movimento ridotto.
- Le icone nuove del kit (etichette, stampante, righello, file, meno, freccia), dal disegno di Lucide come le altre.
