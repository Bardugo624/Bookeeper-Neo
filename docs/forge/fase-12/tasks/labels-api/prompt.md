Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Etichette: gli indirizzi dell'API e il client

## File
- Il server: `crates/bookeeper-core/src/api/labels.rs` e `tests/labels_api.rs`.
- I file generati: `packages/api/openapi.json` e `packages/api/src/schema.d.ts`.
- Il client: `packages/api/src/resources/labels.ts`, `src/index.ts`, `src/transport.ts` e il test nuovo `src/labels.test.ts`.
- `apps/desktop/src-tauri/src/dispatch.rs`.

## Cosa fare
- Gli indirizzi della sezione «API» del contratto, tutti in `api/labels.rs` e nel suo `Doc` di utoipa:
  - le operazioni con un parametro nel percorso documentano il 404;
  - il vecchio `POST /labels/pdf` è `deprecated`.
- Usano `label_queue` (`labels-store`) e `labels` (`labels-render`). Il PDF si disegna in `spawn_blocking` come oggi.
- In modo `print`, la numerazione e il disegno usano gli stessi dati: numera, rileggi i libri, poi disegna.
- `lang` vale `it` se manca.
- Il client TS ha le funzioni del contratto. `labelsSheet` legge le tre intestazioni.
- Esporta da `index.ts` i tipi della richiesta del foglio e della coda.
- Le intestazioni `x-labels-count`, `x-labels-numbered` e `x-labels-skipped` vanno in `RAW_HEADERS` e in `EXPOSED_RESPONSE_HEADERS`.
- Rigenera `openapi.json` e `schema.d.ts` con i comandi delle «Prove comuni».

## Test
- `tests/labels_api.rs`:
  - `queue_lists_new_books_moved_books_and_rows`;
  - `count_matches_the_queue`;
  - `guests_cannot_see_the_queue`;
  - `sheet_preview_does_not_number_books`;
  - `sheet_print_numbers_books_and_reports_it`;
  - `sheet_keeps_the_item_order`;
  - `sheet_rejects_a_bad_first_cell_or_offset`;
  - `sheet_skips_unknown_items`;
  - `test_page_ignores_items`;
  - `printed_takes_books_and_rows_off_the_queue`;
  - `resolve_book_and_row_codes`;
  - `resolve_unknown_is_404`;
  - `resolve_text_is_422`;
  - `old_pdf_route_still_works`.
- `packages/api/src/labels.test.ts`: ogni funzione chiama il percorso e il metodo giusti; `labelsSheet` legge `count`, `numbered` e `skipped`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test labels_api --test openapi_errors` passa.
- `cargo test -p bookeeper-core --test openapi -- --include-ignored` passa con lo snapshot rigenerato.
- `npm test -w @bookeeper/api` e `npm run typecheck -w @bookeeper/api` passano.
- `cargo check -p bookeeper-desktop` passa, se si compila in questo ambiente; altrimenti `cargo fmt --check` sul file.
