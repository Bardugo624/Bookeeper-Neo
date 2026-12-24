# Contratto della fase 16 (etichette, secondo giro)

Prima di tutto leggi:
- la specifica, `docs/superpowers/specs/2026-12-24-etichette-2-design.md`: comportamento, testi, regole;
- gli stati disegnati, `docs/superpowers/specs/2026-12-24-etichette-2/`: la composizione da seguire;
- `DESIGN.md` e `apps/desktop/.impeccable/surfaces/src-modules-labels-labelspage-tsx.md` per i compiti con interfaccia.

Qui ci sono le interfacce fra i compiti: non si cambiano. Quello che non è scritto resta come oggi.

## Parole

- **Lotto** (`batch`): un PDF creato, con dentro ciò che è stampato. `pending` finché nessuno risponde, poi `answered`.
- **Foglio iniziato** (`sheet`): la prossima casella libera, una per formato e per libreria.
- **Pagina** (`page`): un foglio del lotto, da 0. **Casella** (`cell`): da 1.
- **Esito** di una voce: `good`, `redo` (uscita male), `not_out` (il suo foglio non è uscito). `null` finché il lotto è in attesa.

## Codici ed etichetta del mobile (`crates/bookeeper-core/src/labels.rs`)

- `shelf_code(12)` è `SH:12`.
- `parse_code` accetta anche `^SH:([1-9][0-9]{0,9})$` → `ParsedCode::Shelf { label_code }`. Le forme di oggi non cambiano.
- `LabelItem::Shelf { label_code: i64, shelf_name: String, room_name: Option<String> }`:
  - riga 1, il numero del mobile, Bold, con le regole della collocazione;
  - riga 2, il nome, SemiBold; riga 3, la stanza, Regular; senza stanza la riga 3 non c'è;
  - sulla striscia la riga 2, accanto al numero, dice «{nome} · {stanza}», o solo il nome.

## Dati (`crates/bookeeper-core/src/db/migrations/0009_label_batches.sql`)

```sql
CREATE TABLE label_sheets (
  library_id TEXT NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
  format     TEXT NOT NULL CHECK (format IN ('dorso','striscia','grande')),
  next_cell  INTEGER NOT NULL CHECK (next_cell BETWEEN 1 AND 84),
  rev        INTEGER NOT NULL DEFAULT 1,   -- cresce a ogni scrittura
  updated_at INTEGER NOT NULL,
  updated_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  PRIMARY KEY (library_id, format)
);
CREATE TABLE label_batches (
  id TEXT PRIMARY KEY,
  library_id  TEXT NOT NULL REFERENCES libraries(id) ON DELETE CASCADE,
  created_at  INTEGER NOT NULL,
  created_by  TEXT REFERENCES users(id) ON DELETE SET NULL,
  format      TEXT NOT NULL CHECK (format IN ('dorso','striscia','grande')),
  first_cell  INTEGER NOT NULL,
  outlines    INTEGER NOT NULL DEFAULT 0,
  lang        TEXT NOT NULL CHECK (lang IN ('it','en')),
  status      TEXT NOT NULL CHECK (status IN ('pending','answered')),
  answered_at INTEGER,
  answered_by TEXT REFERENCES users(id) ON DELETE SET NULL,
  sheet_rev   INTEGER NOT NULL,            -- rev del foglio alla creazione; 0 = nessuna riga
  undo_cell   INTEGER,                     -- casella da rimettere annullando; NULL = il foglio non è stato toccato
  undo_rev    INTEGER                      -- rev del foglio subito dopo la risposta
);
CREATE UNIQUE INDEX label_batches_one_pending ON label_batches(library_id) WHERE status = 'pending';
CREATE INDEX label_batches_recent ON label_batches(library_id, created_at DESC);
CREATE TABLE label_batch_items (
  batch_id    TEXT NOT NULL REFERENCES label_batches(id) ON DELETE CASCADE,
  pos         INTEGER NOT NULL,            -- da 0, nell'ordine di stampa
  kind        TEXT NOT NULL CHECK (kind IN ('book','row','shelf')),
  book_id     TEXT REFERENCES books(id) ON DELETE SET NULL,
  shelf_id    TEXT REFERENCES shelves(id) ON DELETE SET NULL,
  progressive INTEGER,                     -- solo i libri
  title       TEXT,                        -- solo i libri
  label_code  INTEGER,                     -- stampato; NULL = libro non collocato
  shelf_row   INTEGER,                     -- stampato, da 1; NULL per un mobile o un libro non collocato
  shelf_name  TEXT,
  room_name   TEXT,
  outcome     TEXT CHECK (outcome IN ('good','redo','not_out')),
  had_print   INTEGER,                     -- alla risposta: c'era già una registrazione?
  prev_code   INTEGER,
  prev_row    INTEGER,
  prev_at     INTEGER,
  PRIMARY KEY (batch_id, pos)
);
```

Per i libri `shelf_id` è il mobile della collocazione stampata.

**Backup:** le tre tabelle entrano in `TABLES`, limitate alla libreria. Un lotto col suo `id` già preso da un'altra libreria ne prende uno nuovo e le voci lo seguono. `book_id` e `shelf_id` seguono i nuovi id; se il libro o il mobile non c'è, diventano NULL. Gli utenti sconosciuti diventano NULL. Un archivio senza queste tabelle si ripristina con le tabelle vuote.

## Nucleo: `crates/bookeeper-core/src/label_batches.rs`

Un modulo nuovo. `format` è `labels::FormatId`, `lang` è `labels::Lang`. Le funzioni che scrivono usano una transazione `BEGIN IMMEDIATE`.

```rust
pub struct Sheet { pub format: FormatId, pub next_cell: u32, pub updated_at: Option<i64>, pub updated_by: Option<String> } // updated_by è il nome
pub enum NewItem { Book(String), Row { label_code: i64, row: i64 }, Shelf { label_code: i64 } }
pub struct NewBatch { pub format: FormatId, pub first_cell: u32, pub outlines: bool, pub lang: Lang, pub items: Vec<NewItem> }
pub enum Outcome { Good, Redo, NotOut }
pub struct BatchItem { pub pos: i64, pub page: u32, pub cell: u32, pub kind: ItemKind, pub book_id: Option<String>, pub shelf_id: Option<String>,
    pub progressive: Option<i64>, pub title: Option<String>, pub label_code: Option<i64>, pub shelf_row: Option<i64>,
    pub shelf_name: Option<String>, pub room_name: Option<String>, pub outcome: Option<Outcome> }
pub enum ItemKind { Book, Row, Shelf }
pub struct Batch { pub id: String, pub created_at: i64, pub created_by: Option<String>, pub format: FormatId, pub first_cell: u32,
    pub outlines: bool, pub lang: Lang, pub count: i64, pub books: i64, pub rows: i64, pub shelves: i64,
    pub sheets: u32, pub last_cell: u32, pub pending: bool, pub answered_at: Option<i64>, pub answered_by: Option<String>,
    pub good: i64, pub redo: i64, pub not_out: i64, pub can_undo: bool, pub shelf_name: Option<String> }
pub struct Answer { pub redo: Vec<i64>, pub not_out: Vec<u32> }   // posizioni; pagine
pub enum BatchError { Pending, Answered, NotLast, NotFound, Empty, BadAnswer, Db(rusqlite::Error) }

pub fn sheets(conn, library_id) -> rusqlite::Result<Vec<Sheet>>;      // sempre tre, nell'ordine dorso, striscia, grande
pub fn set_sheet(conn, library_id, user_id, format, next_cell: u32, only_if_unset: bool, now) -> rusqlite::Result<Sheet>;
pub fn create(conn, library_id, user_id, new: &NewBatch, now) -> Result<(Batch, usize /* saltate */), BatchError>;
pub fn list(conn, library_id) -> rusqlite::Result<Vec<Batch>>;        // il più recente prima
pub fn get(conn, library_id, id) -> Result<Batch, BatchError>;
pub fn items(conn, library_id, id) -> Result<Vec<BatchItem>, BatchError>;
pub fn answer(conn, library_id, user_id, id, answer: &Answer, now) -> Result<Batch, BatchError>;
pub fn undo(conn, library_id, user_id, id, now) -> Result<Batch, BatchError>;
pub fn discard(conn, library_id, id) -> Result<(), BatchError>;
```

Regole:

- **`set_sheet`** alza `rev` a ogni scrittura. Con `only_if_unset` non tocca una riga che c'è già e restituisce quella.
- **`create`:**
  - `Pending` se c'è già un lotto in attesa;
  - numera i libri senza numero come `number_books(…, save: true)`, nella stessa transazione: se la creazione fallisce, nessun numero resta;
  - fotografa ogni voce; toglie i doppioni tenendo il primo; salta e conta gli sconosciuti; `Empty` se non resta niente;
  - non tocca il foglio.
- **Pagine e caselle:** da `first_cell` sulla pagina 0; le pagine dopo partono da 1. `last_cell` è l'ultima casella usata sull'ultima pagina.
- **`answer`:** `Answered` se ha già una risposta; `BadAnswer` per una posizione o una pagina che non c'è. Una voce in una pagina di `not_out` è `NotOut` anche se è in `redo`. Per ogni voce salva la registrazione che c'era (`had_print`, `prev_*`), poi:
  - `good`, libro: registra `label_code` e `shelf_row` **del lotto**, `printed_at = now`; ripiano: registra mobile e ripiano;
  - `redo`: cancella la registrazione se oggi risulta a posto (la collocazione registrata è uguale a quella di oggi; un ripiano registrato lo è sempre); altrimenti la lascia;
  - `not_out`: niente;
  - libro o mobile eliminato, ripiano che non esiste più, etichetta di mobile: solo l'esito.
- **Il foglio dopo la risposta:** si guarda l'ultima pagina uscita. `next_cell` è la casella dopo l'ultima usata lì, oppure 1 se quella era l'ultima del foglio. Se non è uscita nessuna pagina, o se `rev` del foglio non è più `sheet_rev`, il foglio non si tocca. Una riga che non c'è si crea, e annullando torna a 1.
- **`undo`:** solo sul lotto più recente, e solo se nessuno è in attesa; se no `NotLast`. Rimette ogni registrazione com'era, azzera gli esiti, riporta il lotto in attesa. Rimette il foglio solo se `rev` è ancora `undo_rev`; poi `sheet_rev` diventa il `rev` di adesso.
- **`discard`:** solo un lotto in attesa; se no `Answered`.
- **`can_undo`:** vero quando `undo` riuscirebbe.
- **`shelf_name`:** il nome del mobile, se tutte le voci sono dello stesso.
- **Quante:** dopo ogni `create` restano i 50 lotti più recenti; quelli prima si cancellano con le voci.

`label_queue.rs` guadagna:

```rust
pub struct ResolvedShelf { pub shelf_id: String, pub shelf_name: String, pub room_name: Option<String>, pub label_code: i64, pub rows: i64, pub book_count: i64 }
pub fn resolve_shelf(conn, library_id, label_code: i64) -> rusqlite::Result<Option<ResolvedShelf>>;
```

## API

Tutto sotto `/api/v1/labels`, tutto con `who.require(Role::Member)`, tranne `resolve`. Un id sconosciuto o di un'altra libreria dà 404.

- **`GET /sheets`** → `{ "sheets": [{ "format", "next_cell", "updated_at": int|null, "updated_by": string|null }] }`.
- **`PUT /sheets/{format}`** con `{ "next_cell": 25, "only_if_unset": false }` → 200, il foglio. 422 se la casella non è fra 1 e quelle del formato; 404 per un formato sconosciuto.
- **`POST /batches`** con `{ "format", "first_cell", "outlines", "lang", "items": [SheetItem] }` → 201 `{ "batch": Batch, "skipped": int }`. Da 1 a 2000 voci. 409 `labels_pending`; 422 come `/sheet`.
- **`GET /batches`** → `{ "batches": [Batch] }`.
- **`GET /batches/{id}/items`** → `{ "items": [BatchItem] }`.
- **`GET /batches/{id}/pdf?x=0&y=0`** → il PDF fatto dalle voci fotografate, con quello spostamento (da −5 a 5, 0 se manca). Stessi byte per lo stesso lotto e lo stesso spostamento.
- **`POST /batches/{id}/answer`** con `{ "redo": [pos], "not_out": [page] }` → 200 `Batch`. 409 `labels_answered`; 422 per `BadAnswer`.
- **`POST /batches/{id}/undo`** → 200 `Batch`. 409 `labels_not_last`.
- **`DELETE /batches/{id}`** → 204. 409 `labels_answered`.
- **`POST /entries`** → le etichette scelte, già in ordine, col posto di oggi: `{ "entries": [LabelEntry], "missing": int, "shelf_name": string|null }`. La richiesta ha **una** di queste tre chiavi, se no 422:
  - `"books": [id]` (da 1 a 2000), nell'ordine chiesto;
  - `"shelf": { "shelf_id", "rows": [int]|null, "books": bool, "row_labels": bool, "shelf_label": bool }`: `null` = tutti i ripiani. Prima il mobile, poi ogni ripiano con davanti la sua etichetta e dietro i libri per posto. Senza e-book e audiolibri;
  - `"batch": id`: le voci del lotto, nell'ordine di allora. `missing` conta libri, ripiani e mobili che non ci sono più.
  - `LabelEntry` = `{ "kind": "book", "book": LabelBook } | { "kind": "row", "row": LabelRow } | { "kind": "shelf", "shelf": LabelShelf }`; `LabelShelf` = `{ "shelf_id", "shelf_name", "room_name": string|null, "label_code", "rows" }`.
- **`SheetItem`** guadagna `{ "shelf": { "label_code": 12 } }`, anche in `POST /sheet`.
- **`GET /resolve?code=SH:12`** → `{ "kind": "shelf", "shelf_id", "shelf_name", "room_name", "label_code", "rows", "book_count" }`.
- **In JSON** `Batch` ha i campi della struttura, ma con `"status": "pending" | "answered"` al posto di `pending`; `BatchItem` ha `"kind": "book" | "row" | "shelf"` e `"outcome": "good" | "redo" | "not_out" | null`.
- **Restano com'erano** `queue`, `count`, `books`, `sheet`, `printed`, `pdf`: un'app non aggiornata continua a funzionare.

**Client TS** (`packages/api/src/resources/labels.ts`): `labelSheets()`, `setLabelSheet(format, nextCell, onlyIfUnset?)`, `createLabelBatch(body)`, `labelBatches()`, `labelBatchItems(id)`, `labelBatchPdf(id, offset)` → `Uint8Array`, `answerLabelBatch(id, { redo, not_out })`, `undoLabelBatch(id)`, `discardLabelBatch(id)`, `labelEntries(body)`. Tipi esportati: `LabelSheet`, `LabelBatch`, `LabelBatchItem`, `LabelEntry`, `LabelShelf`, `LabelEntriesRequest`.

## Computer (`apps/desktop`)

- **`Platform.openFile({ name, bytes, mime }): Promise<void>`**: apre il file nel programma di sistema. Solo PDF. Nel browser apre una scheda nuova.
- **`SheetGrid`** (`modules/labels/SheetGrid.tsx`): le caselle disegnate sopra un foglio, una fermata sola di Tab.

  ```ts
  interface SheetGridProps {
    format: FormatId; offset?: { x: number; y: number };
    label: string;                                  // nome del gruppo
    cell(n: number): { name: string; state: 'used' | 'start' | 'free' | 'mine' | 'redo'; disabled?: boolean; pressed?: boolean };
    onChoose(n: number): void;                      // clic, Invio, Spazio: mai le sole frecce
  }
  ```

  La geometria di A4 e dei formati (`GRID` di `PreviewDialog.tsx`) si sposta in `sheetMath.ts`.
- **`useLabelSheets()`** (`modules/labels/useLabelSheets.ts`): `{ sheet, sheets, setNextCell(n), saving, error }` per il formato di questo computer. Scrive subito, con aggiornamento ottimista. Rilegge al fuoco della finestra e all'apertura dell'anteprima. La prima volta passa al server, con `only_if_unset`, le caselle > 1 di `localStorage`; poi `nextCell` di `labelsDevice` non si usa più.
- **`useBatches()`** (`modules/labels/useBatches.ts`): l'elenco, il lotto in attesa, rispondere, annullare, buttare, aprire il PDF. Ogni scrittura invalida la chiave `useLabelsKey()`.
- **«Non ancora»** si ricorda in `localStorage`, `bookeeper.labels.later`, con l'id del lotto.
- **Indirizzi della pagina:** `/labels`; `/labels?tab=history`; `/labels?books=a,b`; `/labels?shelf={id}&rows=1,2&what=books,rows,shelf` (senza `rows` = tutti); `/labels?batch={id}`; `/labels?reprint={shelf_id}` apre «Ristampa un mobile» con quel mobile.
- **Server vecchio:** se `GET /labels/sheets` risponde 404 la pagina mostra il messaggio della specifica.
- **I testi** stanno in `packages/i18n/src/locales/{it,en}/labels.json`, quelli del telefono in `mscan.json`. In italiano sono quelli della specifica; l'inglese segue il tono di quello che c'è. Le chiavi che non servono più si tolgono.
- **Il mondo visivo** è quello di `DESIGN.md`: componenti del kit, token, nessun colore nuovo. Bersagli di almeno 24 × 24 px. Il fuoco si vede sempre, e si distingue dallo stato della casella.
- **Il movimento** sta dentro `prefers-reduced-motion: no-preference`.

## Prove comuni

- **Rust:** `cargo fmt --check`, `cargo clippy -p bookeeper-core --all-targets -- -D warnings`, i test nominati.
- **OpenAPI:** `UPDATE_OPENAPI=1 cargo test -p bookeeper-core --test openapi -- --include-ignored`, poi `npm run gen -w @bookeeper/api`; `cargo test -p bookeeper-core --test openapi_errors` passa.
- **JS:** `npm test -w <pacchetto>` e `npm run typecheck -w <pacchetto>`; `npm test -w @bookeeper/i18n` se cambiano i testi.
- **Nomi:** `caseCollisions.test.ts` vieta due file che differiscono solo per le maiuscole.
- **Lancio:** `CARGO_TARGET_DIR=/home/user/.cache/bk-cargo-target CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`.
- Non eseguire `playwright install`. Non toccare `ops/`, `.github/`, `CHANGELOG.md` né le versioni.
