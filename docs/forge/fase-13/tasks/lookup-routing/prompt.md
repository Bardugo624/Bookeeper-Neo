Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: le fonti dal prefisso e i campi uniti per qualità

## Cosa fare
- Le sezioni «Quali fonti si chiedono» e «Unione dei campi» del contratto, con `field_sources` e `alternatives` di «Metadati».
- `LookupService` riceve le tre fonti nuove. `loc` riceve i suoi `regions()`.
- L'unione va in `lookup/merge.rs` e la scelta delle fonti in `lookup/routing.rs`: sono funzioni pure, con i loro test. `mod.rs` resta l'orchestra.
- La memoria e il «non trovato» seguono le regole di oggi, contando le fonti chieste nei due giri.

## Anna's Archive non conta
Dalla VPS Anna's risponde sempre 403. Da questo compito in poi, un errore della fonte nascosta **non** impedisce più di ricordare il «non trovato»: contano solo le fonti visibili chieste. Il test `a_hidden_source_failure_still_caches_not_found` lo prova; il vecchio test che diceva il contrario si aggiorna.

## Test
`tests/lookup_merge.rs`, con fonti finte:
- `an_italian_isbn_asks_sbn_google_and_open_library_first`;
- `the_second_round_runs_only_without_a_title`;
- `the_report_lists_only_asked_sources_in_contract_order`;
- `the_national_library_wins_title_and_authors`;
- `google_wins_pages_and_description`;
- `language_falls_back_to_the_prefix`;
- `field_sources_name_who_gave_each_field`;
- `alternatives_list_other_values_once` (uguali dopo la normalizzazione: nessuna alternativa; al massimo 3);
- `the_open_library_cover_by_isbn_is_always_last` e non conta come contributo;
- `subjects_are_merged_without_duplicates`.

I test di oggi (`lookup_api.rs` e gli altri) passano; dove contavano quattro fonti fisse si adeguano al contratto.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_merge --test lookup_api --test lookup_national --test lookup_sbn --test lookup_loc` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
