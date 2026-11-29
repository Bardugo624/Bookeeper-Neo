Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: SBN riprova e legge la scheda completa

## Cosa fare
La sezione «SBN più solido» del contratto, più `regions()` di SBN e i caratteri di non ordinamento tolti dal titolo. I file veri sono in `tests/fixtures/sbn/`: la ricerca, la scheda completa e l'errore del 28 novembre.

Nei test la pausa della riprova si può accorciare (un campo della fonte), così non durano 700 ms.

## Test
`tests/lookup_sbn.rs`, con un server finto:
- `an_error_reply_is_retried_once_and_then_succeeds` (prima risposta: `error-solr.json`; seconda: il record);
- `two_error_replies_are_an_error`;
- `a_5xx_is_retried`;
- `the_full_record_adds_pages_language_series_and_dewey` (947 pagine, «it», «Oscar draghi. Urania», `dewey` «823.914», soggetto «Narrativa inglese, 1945-1999»);
- `a_failed_full_record_keeps_the_brief_data`;
- `nonsorting_marks_are_stripped_from_the_title`;
- i test di oggi passano.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_sbn` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
