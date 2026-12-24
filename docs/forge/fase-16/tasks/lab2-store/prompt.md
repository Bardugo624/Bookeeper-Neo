Leggi prima `docs/forge/fase-16/CONTRATTO.md`, soprattutto «Dati» e «Nucleo».

# Nucleo: i lotti e il foglio iniziato

## Cosa fare
- La migrazione `0009_label_batches.sql`, esattamente come nel contratto, e la sua voce in `MIGRATIONS`. In `tests/db.rs` le versioni passano da 8 a 9.
- Il modulo `src/label_batches.rs`, dichiarato in `src/lib.rs`, con tutte le funzioni e le regole del contratto.
- `resolve_shelf` in `label_queue.rs`.
- Il backup in `backup.rs`, come nel contratto.

Un caso che oggi è sbagliato e deve diventare giusto: il PDF si crea, il libro si sposta, poi si risponde «Sì». La registrazione deve dire il posto **stampato**, e il libro deve uscire dalla coda come nuovo e rientrare come spostato.

`number_books` apre una transazione sua: dentro `create` non si può annidare. Dividi la parte che lavora da quella che apre la transazione, senza cambiare la firma pubblica.

## Test
`tests/label_batches.rs`:
- `a_batch_waits_until_answered` e `only_one_batch_waits` (anche da due connessioni insieme: una vince, l'altra ha `Pending`);
- `a_failed_create_leaves_no_numbers`;
- `items_keep_what_was_printed_after_the_book_changes` (titolo, posto, nome del mobile cambiati; libro eliminato; mobile eliminato);
- `a_book_moved_before_the_answer_comes_back_as_moved`;
- `redo_puts_a_label_in_order_back_in_the_queue`, `redo_leaves_new_and_moved_books_in_the_queue`, `redo_of_a_row_puts_it_back`;
- `a_sheet_that_never_came_out_changes_nothing_for_its_labels`;
- `the_sheet_moves_to_the_last_page_that_came_out`: ultima pagina non uscita; prima non uscita ma seconda sì; nessuna uscita; ultima casella piena → 1;
- `a_sheet_changed_by_hand_is_left_alone`;
- `undo_restores_prints_queue_and_sheet`, per libri nuovi, spostati, a posto e ripiani;
- `undo_leaves_a_sheet_changed_since`;
- `undo_is_only_for_the_latest_batch`; `can_undo_says_the_same`;
- `answering_twice_is_refused`; `bad_positions_and_pages_are_refused` (niente cambia);
- `discard_touches_neither_queue_nor_sheet`;
- `fifty_batches_are_kept`;
- `another_library_sees_nothing`;
- `duplicates_are_printed_once`.

`tests/backup.rs`:
- `label_batches_survive_a_backup_round_trip` (in attesa e risposto, col foglio);
- `an_archive_without_label_batches_restores`;
- `a_restored_batch_with_missing_books_is_kept`;
- `label_batches_get_new_ids_when_taken`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test label_batches --test label_queue --test db --test backup` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
