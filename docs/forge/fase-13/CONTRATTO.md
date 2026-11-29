# Contratto della fase 13 (versione 2.5.0)

Vale il contratto della 11A (`docs/forge/fase-11a/CONTRATTO.md`) per quello che qui non cambia: Anna's Archive resta nascosta, il vecchio indirizzo `GET /api/v1/lookup/isbn/{isbn}` resta. Il riquadro «Fonti» è quello di `DESIGN.md` (Impeccable, modalità Operate): qui si estende, senza colori nuovi.

Le risposte vere delle biblioteche stanno in `crates/bookeeper-core/tests/fixtures/{dnb,bnf,bne,sbn}/`. I test le leggono da lì e non vanno in rete.

## Fonti

| id | cosa | indirizzo | prefissi |
|---|---|---|---|
| `sbn` | catalogo nazionale italiano | come oggi | `97888`, `97912` |
| `loc` | Library of Congress | come oggi | `9780`, `9781`, `9798` |
| `dnb` | Deutsche Nationalbibliothek | `https://services.dnb.de/sru/dnb?version=1.1&operation=searchRetrieve&query=num%3D{isbn13}&recordSchema=MARC21-xml&maximumRecords=1` | `9783` |
| `bnf` | Bibliothèque nationale de France | `https://catalogue.bnf.fr/api/SRU?version=1.2&operation=searchRetrieve&query=bib.ean%20adj%20%22{isbn13}%22&recordSchema=dublincore&maximumRecords=1` | `9782`, `97910` |
| `bne` | Biblioteca Nacional de España | `https://catalogo.bne.es/view/sru/34BNE_INST?version=1.2&operation=searchRetrieve&query=alma.isbn%3D{isbn13}&maximumRecords=1` | `97884` |
| `google-books`, `open-library`, `annas-archive` | come oggi | come oggi | tutti |

- **MARC21 (DNB e BNE)**, con un lettore comune `lookup/marc.rs`:
  - titolo da 245 `a`, sottotitolo da 245 `b`;
  - autori da 100 `a`, e da 700 `a` solo se il sottocampo `4` è `aut` o manca del tutto il campo 100;
  - editore da 264 `b` (o 260 `b`), anno da 264 `c` (o 260 `c`): le prime quattro cifre;
  - pagine da 300 `a`: il numero arabo più grande prima di «Seiten», «S.», «p.» o «páginas»;
  - lingua da 041 `a` (o dalle posizioni 35–37 dello 008), da ISO 639-2 a 639-1;
  - classificazione da 082 `a`: la prima che comincia con una cifra;
  - soggetti da 650 `a`, al massimo 8;
  - collana da 490 `a`.
- **Dublin Core (BnF):**
  - `dc:title` è «Titolo / responsabilità»: vale la parte prima di « / », divisa in titolo e sottotitolo su « : »;
  - `dc:creator`: «Saint-Exupéry, Antoine de (1900-1944). Auteur du texte» diventa «Antoine de Saint-Exupéry». Solo i creatori con «Auteur du texte», o tutti se nessuno ha un ruolo;
  - `dc:publisher`: «Gallimard (Paris)» diventa «Gallimard»;
  - `dc:date`: le prime quattro cifre;
  - `dc:format`: «97 p. : …» diventa 97;
  - `dc:language`: «fre» diventa «fr»;
  - la collana da `dc:description` «Collection : Collection Folio ; 3200»: vale «Collection Folio».
- **I nomi** «Cognome, Nome» diventano «Nome Cognome» ovunque, senza date né ruoli.
- **I caratteri di non ordinamento** si tolgono da ogni testo, in tutte le fonti: U+0088, U+0089, U+0098, U+009C.
- **Zero record** è «nessun dato». Una diagnostica SRU, un errore HTTP 5xx o un corpo che non si legge sono un errore della fonte.

## SBN più solido

- **Riprova:** se la risposta è un oggetto con `error`, un HTTP 5xx o un errore di rete, la fonte riprova una volta dopo 700 ms. Solo se anche la seconda fallisce è un errore.
- **La scheda completa:** trovato il record breve, la fonte chiede `…/opacmobilegw/full.json?bid={codiceIdentificativo}` (con il valore codificato per l'URL) e ne prende:
  - le pagine da `descrizioneFisica`: «VIII, 947 p. ; 25 cm» diventa 947;
  - la lingua da `linguaPubblicazione`: ITALIANO → `it`, INGLESE → `en`, FRANCESE → `fr`, TEDESCO → `de`, SPAGNOLO → `es`, LATINO → `la`; le altre niente;
  - la collana da `collezione`;
  - la classificazione da `classificazioneDewey`: «823.914 (23.) NARRATIVA INGLESE, 1945-1999» dà `dewey` «823.914» e il soggetto «Narrativa inglese, 1945-1999».
- **Se la scheda completa fallisce,** valgono i dati del record breve: la fonte resta «trovato».

## Metadati

`Metadata` riceve, oltre ai campi di oggi:

```rust
pub series: Option<String>,
pub dewey: Option<String>,                 // «823.914»
pub subjects: Vec<String>,                 // al massimo 8
pub field_sources: BTreeMap<String, String>, // campo → id della fonte che l'ha dato
pub alternatives: Vec<FieldAlternative>,   // FieldAlternative { field, value, source }
```

- `field_sources` ha una voce per ogni campo riempito fra `title`, `subtitle`, `authors`, `publisher`, `published_year`, `page_count`, `language`, `description`, `genre`, `series`.
- `alternatives`:
  - vale per `title`, `authors`, `publisher`, `published_year`, `page_count`;
  - contiene i valori delle altre fonti diversi da quello scelto, al massimo 3 per campo;
  - due valori sono uguali se coincidono dopo aver messo in minuscolo, compattato gli spazi e tolto la punteggiatura finale;
  - gli autori si scrivono uniti da «; ».

## Quali fonti si chiedono

- **Primo giro:** Google Books, Open Library, Anna's Archive e le biblioteche nazionali il cui prefisso corrisponde all'ISBN.
- **Secondo giro:** solo se dal primo non esce un titolo, le altre biblioteche nazionali.
- **Anna's Archive non conta.** Dalla VPS risponde sempre 403 (pagina di DDoS-Guard). Un suo errore non impedisce di ricordare il «non trovato», non mette libri in coda (`was_unsettled`) e non compare nel rendimento.
- **Il resoconto** elenca solo le fonti chieste, in quest'ordine:
  1. le biblioteche nazionali del prefisso;
  2. `google-books`;
  3. `open-library`;
  4. le altre biblioteche chieste, nell'ordine `sbn`, `loc`, `dnb`, `bnf`, `bne`.

## Unione dei campi

Si sceglie il primo valore non vuoto secondo l'ordine del campo:

| campi | ordine |
|---|---|
| `title`, `subtitle`, `authors`, `publisher`, `published_year`, `series` | biblioteca del prefisso → Google Books → Open Library → altre biblioteche → Anna's |
| `page_count`, `description`, `genre`, `isbn_10` | Google Books → biblioteca del prefisso → Open Library → altre biblioteche → Anna's |
| `dewey`, `subjects` | biblioteca del prefisso → altre biblioteche; i soggetti si uniscono senza doppioni |

- **La lingua:** se nessuna fonte la dà, viene dal prefisso: `97888` e `97912` → `it`, `9783` → `de`, `9782` e `97910` → `fr`, `97884` → `es`, `9780`, `9781` e `9798` → `en`.
- **Le copertine:**
  - i candidati https vanno nell'ordine Google Books, Open Library, gli altri;
  - in fondo va sempre, se non c'è già, `https://covers.openlibrary.org/b/isbn/{isbn13}-L.jpg?default=false`;
  - aggiungere quel candidato non conta come contributo di Open Library.

## Pausa delle fonti e rendimento

- **Pausa:**
  - dopo 3 fallimenti di fila (`error` o `timeout`) entro 10 minuti, la fonte non si chiama per 5 minuti e dà subito `error`;
  - dopo un `rate_limited` la pausa è di 15 minuti e dà subito `rate_limited`;
  - la prima chiamata dopo la pausa è una prova: se riesce, il conto si azzera;
  - `fresh=true` salta la pausa.
- **Rendimento:** per ogni fonte, in memoria dall'avvio, si contano le chiamate, i trovati, i vuoti, i falliti e il tempo totale.

## Il resoconto che arriva man mano

- `SourceStatus` riceve `pending`.
- **`GET /api/v1/lookup/isbn/{isbn}/report?partial=true`:**
  - avvia la ricerca se non è già in corso, oppure usa la memoria;
  - aspetta finché la ricerca è completa o passano 800 ms;
  - risponde con lo stato di quel momento: `metadata` unito dalle fonti arrivate, `providers` con `pending` per quelle in corso, `complete: bool`.
- **Senza `partial`** l'indirizzo aspetta la fine come oggi; `complete` è `true`.
- **Più richieste** per lo stesso ISBN usano la stessa ricerca in corso.
- **La memoria** (trovato, non trovato) segue le regole di oggi e si scrive a ricerca completa.

## Completare più tardi

- **La migrazione `0008_lookup_retries.sql`:**

  ```sql
  CREATE TABLE lookup_retries (
    book_id    TEXT PRIMARY KEY REFERENCES books(id) ON DELETE CASCADE,
    isbn_13    TEXT NOT NULL,
    attempts   INTEGER NOT NULL DEFAULT 0,
    next_at    INTEGER NOT NULL,   -- secondi unix
    created_at INTEGER NOT NULL
  );
  ```

- **Quando entra in coda:**
  - `LookupService` ricorda per un'ora, per ogni ISBN, se l'ultimo resoconto aveva una fonte in `error`, `timeout` o `rate_limited` (`was_unsettled(isbn_13, now)`);
  - quando un libro si crea o riceve un ISBN e per quell'ISBN vale, il libro entra in coda con `next_at` = adesso + 30 minuti.
- **Il lavoro di fondo** (`lookup_queue.rs`), avviato nel server accanto a `backup_schedule` e nell'app per computer dove si apre il nucleo:
  - parte 2 minuti dopo l'avvio, poi ogni 10 minuti;
  - prende al massimo 5 righe scadute;
  - per ognuna rifà la ricerca con `fresh`.
- **Se nessuna fonte è più in errore:**
  - riempie solo i campi **vuoti** del libro: sottotitolo, autori, editore, anno, pagine, lingua, descrizione, e la copertina se manca;
  - il titolo e i campi già scritti non si toccano mai;
  - la riga esce dalla coda e nel registro (`audit`) va una voce `book.completed`.
- **Altrimenti:** `attempts` sale e `next_at` si sposta di 30 minuti, poi 2 ore, 6 ore, 24 ore. Al settimo tentativo la riga esce.
- **Il backup** non comprende `lookup_retries`.

## API

- **`GET /api/v1/lookup/isbn/{isbn}/report`** riceve `partial` e risponde anche con `complete`.
- **`GET /api/v1/lookup/stats`** (`Role::Member`) → 200 `{ "since": int, "providers": [{ "id", "configured": bool, "calls", "found", "empty", "failed", "avg_ms": int, "paused_until": int | null }] }`, per le fonti visibili nell'ordine `sbn`, `google-books`, `open-library`, `loc`, `dnb`, `bnf`, `bne`.
- **Client TS:** `lookupIsbnReport(isbn, { fresh, partial })` e `lookupStats()`.
- Si rigenerano `openapi.json` e `schema.d.ts`.

## Computer e telefono

- **I nomi delle fonti nuove:** «Deutsche Nationalbibliothek», «Bibliothèque nationale de France», «Biblioteca Nacional de España».
- **Man mano:**
  - le app chiedono il resoconto con `partial=true` e richiedono finché `complete` è `true`;
  - se il server non conosce `partial`, `complete` manca e vale come `true`;
  - una fonte `pending` ha il pallino vuoto e il testo «In attesa» (`en`: «Waiting»);
  - il pallino pulsa con l'opacità, solo dentro `prefers-reduced-motion: no-preference`.
- **Il modulo del computer:**
  - si riempie al primo `metadata`;
  - gli arrivi dopo riempiono solo i campi ancora vuoti che la persona non ha toccato.
- **«Altre versioni» (solo computer):**
  - sotto titolo, autori, editore, anno e pagine, se `alternatives` ha voci per quel campo, c'è un bottone `ghost` piccolo «Altre versioni (2)»;
  - apre un `Menu` del kit con le voci «{valore} · {nome della fonte}»; la prima è quella in uso;
  - scegliere una voce scrive il campo.
- **Tag suggeriti (solo computer):** sotto il campo dei tag, «Suggeriti:» e fino a 5 soggetti come `Tag` da premere. Premuto, diventa un tag del libro ed esce dai suggeriti.
- **Genere suggerito (solo computer):**
  - se il genere è vuoto e c'è `dewey`, accanto al campo c'è «Suggerito: Narrativa», da premere;
  - la tabella sta nelle traduzioni (`books.lookup.dewey.*`), dalla più precisa:
    - `8x3` Narrativa, `8x1` Poesia, `8x2` Teatro, `741` Fumetti, `92x` Biografie;
    - poi le centinaia: `0` Informatica e opere generali, `1` Filosofia e psicologia, `2` Religione, `3` Scienze sociali, `4` Linguaggio, `5` Scienze, `6` Tecnologia, `7` Arti, `8` Letteratura, `9` Storia e geografia.
- **Impostazioni, «Fonti ISBN» (solo computer):** una sezione nuova con una riga per fonte:
  - il nome;
  - lo stato: «Attiva», «In pausa fino alle 14:35», «Chiave da configurare»;
  - «Trovati» («12 su 30»);
  - «Tempo medio» («0,8 s»);
  - sotto, «Dall'avvio del server.».

## Prove comuni

Come nel contratto della fase 12: `cargo fmt --check`, `cargo clippy -p bookeeper-core --all-targets -- -D warnings`, i test nominati dal compito, i comandi di rigenerazione di OpenAPI e la regola sui nomi dei test (le stesse maiuscole del componente).
