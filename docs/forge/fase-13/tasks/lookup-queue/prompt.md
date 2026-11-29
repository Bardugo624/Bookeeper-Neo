Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: completare più tardi i libri entrati con una fonte giù

## Cosa fare
La sezione «Completare più tardi» del contratto.
- La migrazione, con la versione dello schema che passa da 7 a 8 nei test.
- `lookup_queue.rs`: mettere in coda, prendere le righe scadute, completare un libro, spostare `next_at`. Sono funzioni che i test chiamano direttamente, con `now` passato da fuori.
- Il lavoro di fondo parte dove parte quello dei backup programmati: `crates/bookeeper-server/src/main.rs`, accanto a `backup::schedule::spawn`.
- Parte anche nell'app per computer, che ha il nucleo dentro: in `apps/desktop/src-tauri/src/lib.rs`, dove si apre lo stato del nucleo (`AppState::open_with_data`). Senza, i libri creati dal computer entrano in coda e nessuno li completa. Il lavoro si avvia una volta sola per stato.
- In `api/books.rs`, creare un libro o cambiargli l'ISBN lo mette in coda quando `was_unsettled` vale.
- La copertina mancante si prende con il codice che c'è già per i candidati.
- `lookup_retries` non entra nel backup. Se un test del backup controlla che ogni tabella sia elencata, questa è un'eccezione dichiarata.

## Test
`tests/lookup_queue.rs`, con fonti finte:
- `a_book_created_after_an_unsettled_report_is_queued`;
- `a_book_created_after_a_clean_report_is_not`;
- `a_due_row_fills_only_empty_fields` (titolo e campi già scritti intatti; editore, anno, pagine riempiti);
- `a_completed_book_leaves_the_queue_and_is_audited`;
- `a_still_failing_source_backs_off` (30 minuti, 2 ore, 6 ore, 24 ore);
- `the_seventh_attempt_gives_up`;
- `deleting_the_book_removes_the_row`;
- `at_most_five_rows_per_tick`.

`tests/db.rs`: la versione 8. `tests/backup.rs`: `lookup_retries_stay_out_of_the_backup`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_queue --test db --test backup --test books_api` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
