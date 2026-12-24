Leggi prima `docs/forge/fase-16/CONTRATTO.md`, soprattutto «API».

# API: i fogli, i lotti e le etichette scelte

## Cosa fare
- Gli indirizzi del contratto, sopra `label_batches` e `label_queue`. `api/labels.rs` è già lungo: i nuovi stanno in `api/label_batches.rs`, registrato dove si registra `labels`.
- Il PDF di un lotto si disegna dalle voci fotografate, mai rileggendo i libri. Il lavoro sta in `spawn_blocking`, come in `labels_sheet`.
- `POST /entries` e la voce `shelf` di `SheetItem`; `resolve` per `SH:12`.
- OpenAPI, `schema.d.ts` e il client TS del contratto.
- `packages/api/src/index.ts` esporta i tipi nuovi.

## Test (`tests/label_batches_api.rs`, `packages/api/src/labels.test.ts`)
- `sheets_start_at_one_and_remember_who_changed_them`; `only_if_unset_keeps_the_first_value`; casella fuori dal formato → 422.
- `a_batch_is_created_listed_answered_and_undone`, di fila, con la coda e il foglio letti dall'API a ogni passo.
- `the_batch_pdf_is_the_same_every_time`, anche dopo aver cambiato titolo e posto dei libri; con uno spostamento diverso cambia.
- `conflicts_have_their_codes`: `labels_pending`, `labels_answered`, `labels_not_last`.
- `guests_are_refused` per ogni indirizzo nuovo; `resolve` resta aperto.
- `another_library_gets_404`.
- `entries_of_a_shelf_follow_the_shelf_order`; `entries_of_a_batch_use_the_place_of_today_and_count_the_missing`; due chiavi insieme o nessuna → 422.
- `old_apps_still_print`: `sheet` in `print` e `printed` come prima, senza creare lotti.
- Client: ogni metodo manda il metodo, l'indirizzo e il corpo giusti.

## Acceptance criteria
- `cargo test -p bookeeper-core --test label_batches_api --test labels_api --test openapi --test openapi_errors` passa.
- `npm test -w @bookeeper/api` e `npm run typecheck -w @bookeeper/api` passano; rigenerare OpenAPI non lascia differenze.
- `cargo clippy --workspace --all-targets -- -D warnings` e `cargo fmt --check` passano.
