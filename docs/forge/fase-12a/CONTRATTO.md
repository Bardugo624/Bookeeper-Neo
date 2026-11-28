# Contratto della fase 12A (versione 2.4.0)

Valgono:
- il contratto della fase 12, `docs/forge/fase-12/CONTRATTO.md`;
- la specifica, `docs/superpowers/specs/2026-11-28-etichette-design.md`, con gli schizzi in `docs/superpowers/specs/2026-11-28-etichette/`.

La revisione da correggere è in `docs/forge/fase-12a/REVISIONE.md`. I numeri «fix N» rimandano alla sua sezione «material_fixes».

## Computer: la pagina

- **La barra del foglio (fix 1):**
  - sta in un piede che si ferma in fondo alla pagina (`position: sticky; bottom: 0`), con lo sfondo `--bk-bg` e 16 px sotto la barra;
  - sopra il piede c'è una sfumatura di 24 px, da trasparente a `--bk-bg`;
  - sotto la barra non si vede mai una riga della lista;
  - l'ultima riga e «Altri N» si possono scorrere fin sopra la barra.
- **Il misuratore nel tema scuro:**
  - il tratto delle caselle libere ha un bordo di 1 px `--bk-border-strong` dentro l'incasso;
  - il quadratino «libere» della legenda ha lo stesso bordo;
  - si leggono nei due temi.
- **«Le hai stampate?» (8b):**
  - a sinistra un riquadro di 40 px su `--bk-accent-surface` con l'icona `file` in `--bk-accent-text`;
  - «Sì, sono stampate» ha l'icona `check`;
  - «Non ancora» è un `Button` `secondary`.
- **Il testo del salvataggio (8d):** `labels.bar.savedAs` ha la forma singolare: «1 etichetta, casella 25» (`en`: «1 label, cell 25»).
- **«nuovo numero» (fix 5):** l'ultima colonna delle righe è `minmax(72px, auto)` e il numero non va mai a capo. «nuovo numero» resta su una riga, allineato a destra con «N. 400».
- **«Calibra la stampante» (8a):** è un `Button` `secondary` con l'icona `ruler`. Nell'intestazione non c'è il menu: il contratto della direzione si aggiorna, il menu non aveva voci.
- **Il suggerimento del gruppo con un mobile scelto (8e):** «Libreria grande, in ordine di scaffale» (`en`: «Libreria grande, in shelf order»).
- **La coda vuota (fix 4):**
  - sotto il messaggio, se `nextCell` del formato scelto è maggiore di 1, c'è una riga con bordo (schizzo `06-vuota.png`);
  - a sinistra, il foglio in miniatura: la griglia del formato, con le caselle usate piene `--bk-border-strong` e quelle libere solo col bordo;
  - a destra, «Sul foglio avviato {formato} restano {n} caselle: la prossima stampa parte dalla {m}.» (`en`: «The started {format} sheet has {n} cells left: the next print starts at {m}.»);
  - `{formato}` è il nome del formato con le misure, come nel menu: «Dorso · 38 × 21 mm»;
  - l'intestazione resta «Ultima stampa oggi», senza il numero di etichette, perché il server non lo conosce.
- **Codice morto:** l'interfaccia `LabelsSelection` e la regola `.barSlot` se ne vanno.

## Computer: l'anteprima e la calibrazione

- **Il foglio (fix 2):**
  - si dimensiona sull'altezza: `aspect-ratio: 210 / 297`, la larghezza segue;
  - si vede intero, con il margine dell'incasso intorno, a 1280×800 e a 960×600.
- **«Si comincia da qui» (fix 3):**
  - nella metà sinistra del foglio l'etichetta si appoggia al bordo sinistro della casella, nella metà destra al bordo destro;
  - nella prima riga sta sotto la casella, altrove sopra;
  - non esce mai dal foglio bianco, a ogni dimensione e in ogni formato.
- **La carta (fix 7):**
  - il foglio è bianco `#ffffff` in tutti e due i temi;
  - le caselle già usate non lo ricoprono con `--bk-surface`: hanno un tratteggio grigio fisso (`rgb(0 0 0 / 0.12)`) su fondo trasparente e un bordo tratteggiato `#b9b2a6`;
  - si leggono su bianco nei due temi;
  - `PreviewDialog.module.css` entra in `literalOk` di `apps/desktop/src/kit/styles.test.ts`: i colori fissi della carta sono voluti.
- **Un errore dell'anteprima:** se una richiesta del PDF fallisce, l'errore e «Riprova» restano finché una richiesta dopo non riesce. Un disegno riuscito di un PDF vecchio non li nasconde.
- **Il disegno della calibrazione:** in ogni casella, il contorno pieno dell'etichetta (`--bk-border-strong`) e sopra, spostata di 2 px, la cornice tratteggiata (`--bk-accent-control`), così il disegno spiega la prova.

## Computer: la barra laterale

**Il conteggio (fix 6):**
- `NavItem` riceve `badgeTone?: 'warn' | 'accent'`; senza, vale `warn`, come oggi per Prestiti;
- Etichette usa `accent`: fondo `--bk-accent-surface-strong`, testo `--bk-on-accent-surface`;
- l'ambra resta solo sulla freccia dei libri spostati e sui prestiti in ritardo.

## Computer: le preferenze

`labelsDevice`:
- tiene le preferenze in memoria e le scrive in `localStorage` quando può;
- se la scrittura fallisce, i valori in memoria restano: una modifica non cancella quella prima.

## Telefono

- **La conferma dopo un'etichetta di libro, mentre riempi un ripiano (8c).** Vale solo per le etichette: una lettura da codice a barre resta la riga di oggi («Libro 2 è già qui · posto 1»). Il risultato del posizionamento dice se viene da un'etichetta o da un codice a barre.
  - è una scheda con un cerchio e l'icona di spunta, il titolo in grassetto e sotto, in grigio, «~~9 · 1~~ → 12 · 3 · l'etichetta va rifatta» (schizzo `08-telefono.png`, a destra);
  - se il libro era già lì: il titolo e «Già su questo ripiano».
- **L'intestazione della sessione:** comincia con la collocazione, «1 · 1» in Inter 700 a cifre tabellari, poi «Libreria grande, ripiano 1».
- **Il suggerimento della fotocamera:**
  - in `/scan` resta quello di oggi;
  - mentre riempi un ripiano: «Inquadra l'etichetta o il codice a barre del libro» (`en`: «Point at the book's label or barcode»);
  - `CameraView` riceve il testo da chi la usa; senza, mostra quello di oggi.
- **Il riquadro del mirino:**
  - è sempre chiaro sulla fotocamera, anche nel tema scuro: `color-mix(in srgb, var(--bk-on-primary) 90%, transparent)`, perché `--bk-on-primary` è bianco nei due temi e il telefono non ammette colori letterali (`apps/mobile/src/styles.test.ts`);
  - oggi usa `--bk-surface` e nel tema scuro diventa nero.
- **Codice morto:** `.kicker` di `RowSheet.module.css` se ne va (8f). «Ripiano» resta il titolo del foglio, perché i sovratitoli non si usano.
- **Dopo un errore di rete:** se poi si legge un'etichetta di ripiano, l'avviso compare e «Riprova» del codice che è fallito resta, finché quel codice non si riprova o se ne legge un altro.

## Nucleo e API

- **`GET /api/v1/labels/resolve`:** `code` è un parametro della query anche nel documento OpenAPI (`#[into_params(parameter_in = Query)]`). Si rigenerano `openapi.json` e `schema.d.ts`; il client TS non cambia comportamento.
- **Il test del vecchio indirizzo** (`route_returns_a_pdf_with_the_skipped_count`) controlla quello che la route disegna, con i dati che il test mette nel database:
  - il PDF restituito ha le pagine attese;
  - `layout_sheet` con gli stessi libri (ripiano 2, non 3) dà le righe attese.

## Lettore

**Le tacche dei capitoli:** sporgono di 2 px sopra e sotto la barra di avanzamento, come prima della 12. L'arrotondamento resta solo sul riempimento:
- il riempimento sta in un contenitore suo che taglia, con il raggio;
- la barra non taglia.
