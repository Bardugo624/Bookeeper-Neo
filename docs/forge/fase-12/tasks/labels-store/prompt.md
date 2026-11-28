Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Etichette: le stampe registrate, la coda e i numeri

## File
- La migrazione `crates/bookeeper-core/src/db/migrations/0007_label_prints.sql` e la sua voce in `MIGRATIONS` (`src/db/mod.rs`).
- `tests/db.rs`: la versione dello schema passa da 6 a 7.
- `src/backup.rs` e `tests/backup.rs`.
- Il modulo nuovo `src/label_queue.rs`, dichiarato in `src/lib.rs`, con i suoi test in `tests/label_queue.rs`.

## Cosa fare
- Crea le due tabelle del contratto, esattamente come sono scritte.
- Scrivi le funzioni `label_queue` del contratto, con le regole della sezione «Dati»: chi è nella coda, «spostato», l'ordine, `last_printed_at`, i formati e-book e audiolibro fuori.
- `number_books` assegna i numeri d'inventario come dice il contratto. Con `save: true` scrive in una transazione e rispetta l'indice unico `idx_books_progressive`.
- `record_printed` scrive o sovrascrive:
  - per i libri, la collocazione di adesso (`label_code` del mobile e `row_index + 1`, oppure NULL);
  - per i ripiani, il mobile trovato dal `label_code` nella libreria. Se il mobile non esiste o il ripiano supera `rows`, la riga si salta.
- `resolve_book` e `resolve_row` cercano solo nella libreria data. `book_count` conta i libri su quel ripiano.
- Backup:
  - le due tabelle entrano in `TABLES`, con le colonne e le clausole `from` che le limitano alla libreria (le righe dei libri passando da `books`, quelle dei ripiani da `shelves`);
  - un archivio senza i loro file si ripristina con le tabelle vuote.

## Test
- `tests/label_queue.rs`:
  - `a_new_book_is_in_the_queue`;
  - `a_printed_book_leaves_the_queue`;
  - `a_book_moved_to_another_row_comes_back_as_moved`;
  - `moving_within_the_same_row_keeps_the_label`;
  - `unplacing_a_printed_book_marks_it_moved`;
  - `ebooks_and_audiobooks_are_left_out`;
  - `new_rows_are_listed_until_printed`;
  - `deleting_a_shelf_forgets_its_row_prints`;
  - `queue_order_follows_the_shelves`;
  - `count_matches_the_queue`;
  - `books_for_labels_keeps_the_order_and_drops_strangers`;
  - `number_books_starts_after_the_max` (con `save: false` niente cambia; con `save: true` i numeri restano);
  - `numbers_do_not_touch_numbered_books`;
  - `resolve_finds_books_and_rows_of_this_library_only`;
  - `last_printed_at_is_the_latest_print`.
- `tests/db.rs`: le versioni che controllavano 6 ora controllano 7.
- `tests/backup.rs`: `label_prints_survive_a_backup_round_trip` e `an_archive_without_label_prints_restores`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test label_queue --test db --test backup` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
