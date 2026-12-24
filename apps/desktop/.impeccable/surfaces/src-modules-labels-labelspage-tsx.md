---
version: 1
slug: "src-modules-labels-labelspage-tsx"
primary_target: "src/modules/labels/LabelsPage.tsx"
related_targets: []
---

# Etichette

Modalità: **Operate**. È la sezione «Etichette» dell'app per computer: la coda delle etichette da stampare per i libri e per i ripiani, l'anteprima del foglio, la calibrazione. Sul telefono la stessa funzione vive nella scansione: un'etichetta letta apre il libro, il ripiano o il mobile. La specifica è in `docs/superpowers/specs/2026-11-28-etichette-design.md`, gli stati disegnati in `docs/superpowers/specs/2026-11-28-etichette/`. Il secondo giro (foglio condiviso, domanda che resta, da rifare, stampe fatte, ristampa) è in `docs/superpowers/specs/2026-12-24-etichette-2-design.md` e nella cartella accanto.

- **Chi:** chi in famiglia cura la libreria, alla scrivania, dopo aver catalogato o riordinato. Poi davanti agli scaffali, col foglio di etichette in mano.
- **Compito:** sapere quali etichette mancano o sono vecchie, stamparle senza sprecare caselle del foglio, attaccarle nel posto giusto.
- **Vincoli:** il mondo visivo è quello dell'app (`DESIGN.md`); italiano e inglese; temi chiaro e scuro; WCAG 2.2 AA; finestra da 1280×800 fino a 960×600; le etichette sono nero su bianco per le stampanti di casa; il PDF si stampa al 100%.
- **Momento da ricordare:** il misuratore del foglio. «46 di 65 caselle»: vedi quante ne usa questa stampa, quante erano già usate e quante restano.

## Direction contract

THESIS: Le etichette sono una coda che si riempie da sola: libri nuovi, libri spostati dopo la stampa, ripiani nuovi. Si stampa quando il foglio conviene, e solo la risposta a «Le hai stampate?» svuota la coda. Ogni PDF è un lotto nel server: la domanda resta finché qualcuno risponde, e si può annullare e ristampare. Rifiuta il dialogo «seleziona e stampa» che stampa una volta e lascia invecchiare le etichette.

OWN-WORLD: Il mondo dell'app, senza colori nuovi. Superfici e neutri caldi del kit; il verde salvia (`--bk-accent-control`) segna «questa stampa», l'ambra (`--bk-warn`) solo la freccia dei libri spostati. Le collocazioni sono in Inter 600 con cifre tabellari, i titoli delle pagine in Lora. Controlli del kit: `PageHeader`, `Button`, `Select`, `Dialog`, `IconButton`, `Menu`, `EmptyState`, e la casella di `SelectionCheckbox` dei libri. Le etichette stampate sono nero su bianco, Inter incorporato, il codice Data Matrix a sinistra e la collocazione grande.

STORY: Chi cataloga libri nuovi o li sposta trova «Etichette · 23» nella barra laterale. La pagina li raggruppa: senza etichetta, spostati dopo la stampa, ripiani nuovi, in ordine di scaffale. Si spunta, si sceglie il formato, il misuratore dice quante caselle del foglio si useranno. L'anteprima mostra il PDF vero: si tocca la prima casella libera del foglio che si ha in mano. Dopo il PDF la barra chiede «Le hai stampate?», e qualcuna può essere da rifare. Davanti allo scaffale, il telefono legge l'etichetta di un ripiano e lo riempie: si scansionano i libri da mettere lì.

FIRST VIEWPORT: Finestra 1280×800. Barra laterale con «Etichette» e il conteggio, fra Scaffali e Prestiti. Titolo «Etichette» (Lora 30), sotto «23 da stampare · ultima stampa il 14 novembre»; a destra «Calibra la stampante» (bottone secondario; il menu è stato tolto perché non aveva voci). Filtro «Mobile: Tutti». Tre gruppi con intestazione in maiuscoletto e casella a tre stati, righe da 46 px: casella, titolo e autore, collocazione «4 · 2» in grassetto tabellare (per gli spostati «7 · 2» barrato → «9 · 1»), «N. 412». In basso, sospesa sopra la lista, la barra del foglio: formato, misuratore a tre tratti con «22 etichette, dalla casella 25» e «46 di 65 caselle», il bottone primario «Anteprima».

FORM: «A · Coda da etichettare», scelta dal proprietario fra tre strutture: coda da etichettare, stampa rapida, dal mobile allo scaffale. Posizione nella lista: 3 (la struttura del tiro). seed: seed:7ba6064fe0a060b3.

SIGNATURE: Il misuratore del foglio, a tre tratti: caselle già usate (tratteggio su `--bk-inset`), questa stampa (verde), libere (incassate). Segue le spunte con la larghezza in `--bk-dur` `--bk-ease`, e con il movimento ridotto cambia di colpo. Nell'anteprima la prima casella libera si sceglie toccandola sul foglio disegnato, con «Si comincia da qui». Dopo «Sì, tutte» le righe stampate escono dalla coda in `--bk-dur-fast` e il conteggio nella barra laterale scende.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
