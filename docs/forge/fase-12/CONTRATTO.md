# Contratto della fase 12 (versione 2.4.0)

Prima di tutto leggi:
- la specifica, `docs/superpowers/specs/2026-11-28-etichette-design.md`;
- gli stati disegnati, `docs/superpowers/specs/2026-11-28-etichette/`;
- il contratto della direzione, `apps/desktop/.impeccable/surfaces/src-modules-labels-labelspage-tsx.md` (Impeccable, modalità Operate, mondo di `DESIGN.md`).

Gli schizzi sono la composizione da seguire. I testi esatti sono nella specifica. Qui ci sono le interfacce fra i compiti: non si cambiano.

## Formati

Pagina A4, 210 × 297 mm. Misure in mm.

| `FormatId` | etichetta | colonne × righe | per foglio | margine sinistro | margine alto | passo orizzontale | passo verticale |
|---|---|---|---|---|---|---|---|
| `dorso` | 38,1 × 21,2 | 5 × 13 | 65 | 4,75 | 10,7 | 40,6 | 21,2 |
| `striscia` | 46 × 11,1 | 4 × 21 | 84 | 5,95 | 15,95 | 50,7 | 12,7 |
| `grande` | 48 × 25 | 4 × 11 | 44 | 9 | 11 | 48 | 25 |

- **In JSON** i formati sono `"dorso"`, `"striscia"`, `"grande"`.
- **Le caselle** si contano da 1, per righe: da sinistra a destra, dall'alto in basso.
- **Su più pagine:** si comincia da `first_cell` sulla prima pagina; le pagine dopo ripartono dalla casella 1.

## Codici

- **Libro:** `book_code(412)` è `BK:412`.
- **Ripiano:** `row_code(12, 3)` è `SH:12.3`; il ripiano si conta da 1.
- **`parse_code`:**
  - toglie gli spazi ai lati;
  - accetta solo `^BK:([1-9][0-9]{0,9})$` e `^SH:([1-9][0-9]{0,9})\.([1-9][0-9]?)$`, con il ripiano fra 1 e 12;
  - con tutto il resto restituisce `None`.
- **Data Matrix:**
  - solo quadrati (`SymbolList::default().enforce_square()`);
  - un modulo di margine dentro la casella del codice;
  - moduli pieni, neri `#000000`.
- **`location_text`** è `"{label_code} · {row}"`: U+00B7 fra due spazi normali.

## Etichetta

Misure in mm dall'angolo in alto a sinistra della casella, già spostata dalla calibrazione. Corpi in pt. Carattere Inter 4.1, i cui file sono in `crates/bookeeper-core/assets/fonts/`. Il testo è nero.

| | `dorso` | `striscia` | `grande` |
|---|---|---|---|
| margine interno a sinistra e a destra | 1,6 | 1,3 | 2 |
| lato della casella del codice | 9 | 8,4 | 12 |
| spazio fra codice e testo | 2 | 1,8 | 2,5 |

Il codice sta al margine interno sinistro, centrato in verticale. Il testo va dalla fine dello spazio al margine interno destro. Le righe di testo, per formato:

| riga | `dorso` | `striscia` | `grande` |
|---|---|---|---|
| 1 · la collocazione, Bold | ≤ 25 pt, base 9,3 | ≤ 15 pt, base 6,0 | ≤ 28 pt, base 10,5 |
| 2 · «N. 412», SemiBold | 8 pt, base 13,6 | 7,5 pt, sulla riga 1 dopo 1,6 mm | 9 pt, base 15,2 |
| 3 · il titolo, Regular | 7 pt, base 17,2 | 6,5 pt, base 9,4 | 7,5 pt, base 19,4 |

- **La collocazione:**
  - usa il corpo più grande che entra, mai sotto 12 pt (sulla striscia mai sotto 9 pt);
  - sulla striscia deve entrare insieme a «N. 412».
- **Il titolo:** una riga sola, troncata con «…» alla larghezza del testo.
- **Le larghezze** si misurano con `ttf-parser` (avanzamenti dei glifi).
- **Ripiano:**
  - riga 1, la collocazione;
  - riga 2, il nome del mobile (SemiBold);
  - riga 3, «ripiano 3» (Regular);
  - sulla striscia la riga 2 dice «{nome} · ripiano 3» e la riga 3 non c'è.
- **Libro non collocato:**
  - riga 1, «N. 412» in Bold, con le regole della collocazione;
  - riga 2, il titolo, nella posizione della riga 3.
- **Lingua:**
  - `it`: «N. {n}», «ripiano {n}»;
  - `en`: «No. {n}», «shelf {n}».
- **`outlines`:** tratteggio grigio `#9a9a9a`, linea da 0,25 pt, trattini e spazi da 2 pt. Solo intorno alle caselle stampate.
- **`offset_mm`:** sposta tutta la pagina; x verso destra, y verso il basso, da −5 a 5.
- **Pagina di prova:**
  - ogni casella ha il bordo e una croce di 3 mm al centro;
  - nel margine alto, centrato, Regular 8 pt: «Pagina di prova · {formato} · spostamento {x} / {y} mm · stampa al 100%»;
  - in `en`: «Test page · {format} · offset {x} / {y} mm · print at 100%».
- **Il PDF:**
  - è deterministico: gli stessi dati danno gli stessi byte;
  - i tre pesi di Inter sono incorporati e ridotti ai caratteri usati;
  - nessuna data e nessun id casuale.

## Nucleo: le interfacce (`crates/bookeeper-core`)

`labels` (compito `labels-render`), con `krilla = { version = "0.8.2", default-features = false, features = ["simple-text"] }` e `ttf-parser = "0.25"`:

```rust
pub enum FormatId { Dorso, Striscia, Grande }            // serde: "dorso" | "striscia" | "grande"
pub struct SheetFormat { pub id: FormatId, pub cols: u32, pub rows: u32, pub label_w_mm: f32, pub label_h_mm: f32,
    pub margin_left_mm: f32, pub margin_top_mm: f32, pub pitch_x_mm: f32, pub pitch_y_mm: f32 }
impl SheetFormat { pub fn cells(&self) -> u32 }
pub fn sheet_format(id: FormatId) -> &'static SheetFormat;
pub struct Location { pub label_code: i64, pub row: i64 }   // row da 1
pub enum LabelItem {
    Book { progressive: i64, title: String, location: Option<Location> },
    Row { label_code: i64, row: i64, shelf_name: String },
}
pub enum Lang { It, En }                                   // serde: "it" | "en"
pub struct SheetOptions { pub format: FormatId, pub first_cell: u32, pub offset_mm: (f32, f32), pub outlines: bool, pub lang: Lang }
pub enum ParsedCode { Book { progressive: i64 }, Row { label_code: i64, row: i64 } }
pub fn book_code(progressive: i64) -> String;
pub fn row_code(label_code: i64, row: i64) -> String;
pub fn parse_code(text: &str) -> Option<ParsedCode>;
pub fn location_text(location: &Location) -> String;
pub enum Weight { Regular, SemiBold, Bold }
pub struct TextRun { pub text: String, pub x_mm: f32, pub baseline_mm: f32, pub size_pt: f32, pub weight: Weight }
pub struct PlacedLabel { pub page: u32, pub cell: u32, pub x_mm: f32, pub y_mm: f32, pub code: String, pub runs: Vec<TextRun> }
pub fn layout_sheet(items: &[LabelItem], options: &SheetOptions) -> Result<Vec<PlacedLabel>, LabelError>;
pub fn render_sheet(items: &[LabelItem], options: &SheetOptions) -> Result<Vec<u8>, LabelError>;
pub fn render_test_page(format: FormatId, offset_mm: (f32, f32), lang: Lang) -> Result<Vec<u8>, LabelError>;
// Restano, per il vecchio indirizzo: `Label`, `LabelError`, `render_pdf(&[Label])`.
// Ora `render_pdf` disegna con `grande` dalla casella 1, in italiano.
// Se ne vanno `label_code` e il codice a 12 cifre.
```

`label_queue` (compito `labels-store`): un modulo nuovo, `crates/bookeeper-core/src/label_queue.rs`.

```rust
pub enum Reason { New, Moved, Current }                   // serde: "new" | "moved" | "current"
pub struct QueueLocation { pub shelf_id: String, pub shelf_name: String, pub room_name: Option<String>, pub label_code: i64, pub row: i64, pub slot: i64 }
pub struct Printed { pub label_code: Option<i64>, pub row: Option<i64>, pub printed_at: i64 }
pub struct QueueBook { pub book_id: String, pub title: String, pub authors: Vec<String>, pub progressive_number: Option<i64>,
    pub location: Option<QueueLocation>, pub printed: Option<Printed>, pub reason: Reason }
pub struct QueueRow { pub shelf_id: String, pub shelf_name: String, pub room_name: Option<String>, pub label_code: i64, pub row: i64 }
pub struct Queue { pub books: Vec<QueueBook>, pub rows: Vec<QueueRow>, pub last_printed_at: Option<i64> }
pub struct QueueCount { pub books: i64, pub rows: i64 }
pub struct ResolvedRow { pub shelf_id: String, pub shelf_name: String, pub room_name: Option<String>, pub label_code: i64, pub row: i64, pub book_count: i64 }
pub fn queue(conn: &rusqlite::Connection, library_id: &str) -> rusqlite::Result<Queue>;
pub fn queue_count(conn: &rusqlite::Connection, library_id: &str) -> rusqlite::Result<QueueCount>;
pub fn books_for_labels(conn: &rusqlite::Connection, library_id: &str, book_ids: &[String]) -> rusqlite::Result<Vec<QueueBook>>;
pub fn number_books(conn: &rusqlite::Connection, library_id: &str, book_ids: &[String], save: bool) -> rusqlite::Result<Vec<(String, i64)>>;
pub fn record_printed(conn: &rusqlite::Connection, library_id: &str, book_ids: &[String], rows: &[(i64, i64)], now: i64) -> rusqlite::Result<()>;
pub fn resolve_book(conn: &rusqlite::Connection, library_id: &str, progressive: i64) -> rusqlite::Result<Option<(String, String)>>;
pub fn resolve_row(conn: &rusqlite::Connection, library_id: &str, label_code: i64, row: i64) -> rusqlite::Result<Option<ResolvedRow>>;
```

Note sulle funzioni:

- **`books_for_labels`:**
  - dà i libri nell'ordine chiesto;
  - leva gli id sconosciuti o di un'altra libreria;
  - `reason` può essere `Current`.
- **`number_books`:**
  - dà un numero solo ai libri che non ce l'hanno, nell'ordine della lista;
  - il primo è `MAX(progressive_number) + 1` della libreria (1 se non ce n'è nessuno), poi i successivi;
  - con `save: false` non scrive;
  - con `save: true` scrive dentro una transazione.

## Dati (`crates/bookeeper-core/src/db/migrations/0007_label_prints.sql`)

```sql
CREATE TABLE book_label_prints (
  book_id    TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
  label_code INTEGER,                 -- il mobile stampato sull'etichetta; NULL = il libro non era collocato
  shelf_row  INTEGER,                 -- il ripiano stampato, da 1; NULL insieme a label_code
  printed_at INTEGER NOT NULL,        -- secondi unix
  CHECK ((label_code IS NULL) = (shelf_row IS NULL))
);
CREATE TABLE row_label_prints (
  shelf_id   TEXT NOT NULL REFERENCES shelves(id) ON DELETE CASCADE,
  shelf_row  INTEGER NOT NULL CHECK (shelf_row BETWEEN 1 AND 12),
  printed_at INTEGER NOT NULL,
  PRIMARY KEY (shelf_id, shelf_row)
);
```

- **«Spostato»:**
  - il libro ha una riga in `book_label_prints`;
  - (`label_code`, `shelf_row`) stampati sono diversi da quelli di oggi: `shelves.label_code` e `shelf_books.row_index + 1`, oppure NULL se il libro non è collocato;
  - nel confronto i NULL contano come valori (`IS NOT`).
- **La coda contiene:**
  - i libri senza riga (`new`);
  - quelli spostati (`moved`);
  - i ripiani `1..=rows` di ogni mobile senza riga in `row_label_prints`. Quando si cancella un mobile, le sue righe se ne vanno con lui; un mobile nuovo che riprende lo stesso codice ricomincia da capo.

  Restano fuori i libri con `format` `ebook` o `audiobook`.
- **Ordine:**
  - i libri collocati per `label_code`, ripiano, posto;
  - poi i non collocati, per titolo senza maiuscole e per id;
  - i ripiani per `label_code` e ripiano.
- **`last_printed_at`:** il massimo `printed_at` delle due tabelle, per la libreria.
- **Backup:**
  - le due tabelle entrano in `TABLES` di `backup.rs`;
  - un archivio che non le ha si ripristina con le tabelle vuote.

## API

Tutte le chiamate richiedono `who.require(Role::Member)`, tranne `resolve` e il vecchio `pdf`, che restano aperti a ogni ruolo.

- **`GET /api/v1/labels/queue`** → 200 `LabelQueue`, che è `{ "books": [LabelBook], "rows": [LabelRow], "last_printed_at": int | null }`.
  - `LabelBook` = `{ "book_id", "title", "authors": [string], "progressive_number": int | null, "location": { "shelf_id", "shelf_name", "room_name": string | null, "label_code", "row", "slot" } | null, "printed": { "label_code": int | null, "row": int | null, "printed_at" } | null, "reason": "new" | "moved" | "current" }`. Ripiano e posto si contano da 1.
  - `LabelRow` = `{ "shelf_id", "shelf_name", "room_name": string | null, "label_code", "row" }`.
- **`GET /api/v1/labels/count`** → 200 `{ "books": int, "rows": int, "total": int }`.
- **`POST /api/v1/labels/books`** con `{ "book_ids": [string] }` (da 1 a 2000) → 200 `{ "books": [LabelBook] }`, come `books_for_labels`.
- **`POST /api/v1/labels/sheet`** → 200 `application/pdf`, con il nome `etichette-AAAAMMGG.pdf` e le intestazioni `x-labels-count`, `x-labels-numbered`, `x-labels-skipped`. La richiesta:

  ```json
  { "mode": "preview" | "print" | "test", "format": "dorso" | "striscia" | "grande", "first_cell": 1,
    "offset_mm": { "x": 0, "y": 0 }, "outlines": false, "lang": "it" | "en",
    "items": [ { "book": "<book_id>" } | { "row": { "label_code": 12, "row": 3 } } ] }
  ```

  - **Ordine:** le etichette escono nell'ordine di `items`.
  - **`print`:** numera i libri senza numero con `number_books(…, save: true)`, poi disegna.
  - **`preview`:** usa gli stessi numeri, senza salvarli.
  - **`test`:** ignora `items` ed esce la pagina di prova.
  - **422 se:**
    - fuori da `test`, `items` è vuoto o ha più di 2000 elementi;
    - `first_cell` non è fra 1 e le caselle del formato;
    - un valore di `offset_mm` esce da −5..5.
  - **Elementi sconosciuti:** un libro sconosciuto, un mobile sconosciuto o un ripiano oltre `rows` si salta e si conta in `x-labels-skipped`; se non resta niente, 422.
- **`POST /api/v1/labels/printed`** con `{ "books": [string], "rows": [{ "label_code", "row" }] }` → 204.
  - Per ogni libro salva la collocazione di adesso (o NULL) e `printed_at`, che è l'ora del server.
  - Per ogni ripiano trova il mobile dal `label_code` della libreria e salva una riga; un mobile sconosciuto o un ripiano oltre `rows` si ignora.
  - Una ristampa sovrascrive.
- **`GET /api/v1/labels/resolve?code=BK:412`** → 200 con `{ "kind": "book", "book_id", "title" }` oppure con `{ "kind": "row", "shelf_id", "shelf_name", "room_name": string | null, "label_code", "row", "book_count" }`. 404 se non esiste; 422 se il testo non è un codice di etichetta.
- **`POST /api/v1/labels/pdf`**, il vecchio indirizzo, è deprecato in OpenAPI. Prende la stessa richiesta e dà le stesse risposte di oggi; disegna con `render_pdf`.
- **Intestazioni:** le tre `x-labels-*` vanno in `RAW_HEADERS` (`packages/api/src/transport.ts`) e in `EXPOSED_RESPONSE_HEADERS` (`apps/desktop/src-tauri/src/dispatch.rs`).
- **Client TS** (`packages/api/src/resources/labels.ts`):
  - nuove: `labelsQueue()`, `labelsCount()`, `labelsBooks(bookIds)`, `labelsSheet(body)` → `{ bytes, count, numbered, skipped }`, `labelsPrinted(body)`, `resolveLabel(code)`;
  - `labelsPdf(bookIds)` resta.

## Computer (`apps/desktop`)

- **Il modulo** `src/modules/labels/` ha `routes.tsx` con `nav: { labelKey: 'labels.nav', icon: 'tags', to: '/labels', group: 'main', order: 25, useBadge: useLabelsCount, badgeLabelKey: 'labels.badge', useVisible: useCanWriteLabels }`.
  - `NavItem.useVisible?: () => boolean` è nuovo: la barra laterale non mostra la voce quando restituisce `false`.
  - Il conteggio viene da `GET /labels/count` (`total`).
- **La route** è `/labels`. Con `?books=id1,id2` la pagina è nel modo «Scelti da Libri».
- **Le preferenze del computer** stanno in `localStorage` `bookeeper.labels.device`:
  - la forma è `{ "format": FormatId, "nextCell": { "dorso": n, "striscia": n, "grande": n }, "offset": { "x": mm, "y": mm } }`;
  - letture e scritture stanno in try/catch;
  - i valori di partenza sono `dorso`, tutte le caselle a 1, spostamento 0.
- **Dopo «Sì, sono stampate»:** `nextCell[format] = ((first_cell - 1 + count) % perSheet) + 1`.
- **Il misuratore:**
  - `used = nextCell[format] - 1`;
  - se `used + count <= perSheet` il foglio è uno solo;
  - altrimenti i fogli sono `1 + ceil((used + count - perSheet) / perSheet)` e l'ultimo ha `used + count - perSheet * (sheets - 1)` caselle;
  - sta in una funzione pura con i test.
- **L'anteprima:**
  - pdf.js si importa in modo dinamico da `/reader/foliate-js/vendor/pdfjs/pdf.mjs` (`/* @vite-ignore */`);
  - `GlobalWorkerOptions.workerSrc` è `/reader/foliate-js/vendor/pdfjs/pdf.worker.mjs`;
  - pdf.js sta dietro `renderPdfPage(bytes, pageIndex, canvas)`, che i test sostituiscono;
  - il PDF si rifà 300 ms dopo l'ultima modifica.
- **Le icone nuove** del kit (`packages/ui/src/base/Icon.tsx`) hanno il disegno di Lucide: `tags`, `printer`, `ruler`, `file`, `minus`, `arrowRight`.
- **I testi** stanno nel namespace `labels` (it ed en). Le chiavi che non servono più si tolgono.
- **I componenti:**
  - del kit: `PageHeader`, `Button`, `Select`, `Dialog`, `IconButton`, `Menu`, `EmptyState`, `Toast`;
  - le caselle hanno l'aspetto di `modules/books/SelectionCheckbox.tsx`, più lo stato `indeterminate` per i gruppi.
- **Il movimento:**
  - il misuratore anima la larghezza in `--bk-dur` `--bk-ease`;
  - le righe stampate escono in `--bk-dur-fast`, solo con l'opacità;
  - con `prefers-reduced-motion` tutto cambia di colpo.
- **La versione vecchia del server:** se `GET /labels/queue` risponde 404, la pagina dà il messaggio della specifica.

## Telefono (`apps/mobile`)

- **I formati:**
  - `FORMATS` aggiunge `data_matrix`;
  - zxing aggiunge `BarcodeFormat.DATA_MATRIX`;
  - il tipo `BarcodeFormat` e `platform.test.ts` si aggiornano.
- **`classifyCode`** riconosce i codici di etichetta (`{ kind: 'label', code }`), con le stesse espressioni del nucleo.
- **In `/scan`**, il codice si risolve con `resolveLabel`:
  - un libro apre `/books/{id}`;
  - un ripiano apre il foglio del ripiano (schizzo 08), con due bottoni:
    - «Riempi questo ripiano» porta a `/scan/shelf?shelf={shelf_id}&row={row}`, che salta la scelta del ripiano;
    - «Vedi i libri» porta a `/shelves/{shelf_id}`.
  - Senza rete, il messaggio della specifica.
- **Mentre si riempie un ripiano:**
  - l'etichetta di un libro mette quel libro con `placeBook(id, { shelf_id, row_index })`;
  - l'etichetta di un ripiano dà l'avviso;
  - per un libro che era altrove, la conferma dice «l'etichetta va rifatta».
- **I testi** stanno nel namespace `mscan`.

## Prove comuni

- **Rust:**
  - `cargo fmt --check`;
  - `cargo clippy -p bookeeper-core --all-targets -- -D warnings`;
  - i test che il compito nomina.
- **OpenAPI:**
  - `UPDATE_OPENAPI=1 cargo test -p bookeeper-core --test openapi -- --include-ignored`, poi `npm run gen -w @bookeeper/api`;
  - `cargo test -p bookeeper-core --test openapi_errors` deve passare: ogni operazione con un parametro nel percorso documenta il 404.
- **JS:** `npm test -w <pacchetto>` e `npm run typecheck -w <pacchetto>`.
- **Nomi dei file:** un test porta il nome del suo componente con le stesse maiuscole (`SheetBar.test.tsx`). `caseCollisions.test.ts` vieta due nomi che differiscono solo per le maiuscole.
- **Lancio:** con `CARGO_TARGET_DIR=/home/user/.cache/bk-cargo-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.

## Hotfix (i P3 della 11A)

- **Lettore, la percentuale:**
  - sull'ultima pagina la barra in basso e il cursore dicono 100%;
  - prima della fine resta la regola della 11A, cioè mai 100%: «99%» o «99,x%».
- **Lettore, la barra di avanzamento:**
  - il riempimento cresce con `scaleX`, ma la sua estremità resta arrotondata a ogni percentuale;
  - per esempio, l'arrotondamento sta su un contenitore che taglia (`overflow: hidden` con il raggio) e il riempimento non ha raggio proprio.
- **Lettore, Lora di riserva:** «Times New Roman» e «Times» sono famiglie con un nome, non generiche. Contano come disponibili quando `document.fonts.check` lo dice.
- **VPS, il file `.env`:** la chiave non è mai leggibile da altri, neanche per un momento e neanche se `/opt/bookeeper/.env` esisteva già con permessi larghi.
  - Si scrive in un file temporaneo creato con `mktemp` nella stessa cartella (permessi 600).
  - Poi si sposta con `mv -f` su `/opt/bookeeper/.env`.
  - La chiave passa sempre e solo dallo stdin di ssh.
- **Ricerca ISBN, il testo del «non trovato»:**
  - Quando nessuna fonte ha dati e almeno una ha fallito (`error`, `timeout`, `rate_limited`):
    - computer: «Le fonti che hanno risposto non conoscono questo ISBN. Riprova più tardi, o compila i dati a mano.»;
    - telefono: «Le fonti che hanno risposto non conoscono questo ISBN.»;
    - `en`: «The sources that answered don't know this ISBN. Try again later, or fill in the details by hand.» / «The sources that answered don't know this ISBN.»
  - Quando hanno risposto tutte:
    - computer: «Nessuna fonte conosce questo ISBN. Compila i dati a mano.»;
    - telefono: «Nessuna fonte conosce questo ISBN.»;
    - `en`: «No source knows this ISBN. Fill in the details by hand.» / «No source knows this ISBN.»
