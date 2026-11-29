Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: il resoconto man mano, la pausa delle fonti e il rendimento

## Cosa fare
Nel servizio (`LookupService`), senza toccare l'API:
- la sezione «Pausa delle fonti e rendimento» del contratto (`lookup/breaker.rs`, con l'orologio passato da fuori come `now`);
- la parte del servizio di «Il resoconto che arriva man mano»:
  - `lookup_partial(isbn_13, fresh, now, wait: Duration) -> PartialReport { report, complete }` (`lookup/live.rs`);
  - le richieste per lo stesso ISBN usano la stessa ricerca in corso;
  - `lookup_report` di oggi resta e aspetta la fine;
- `was_unsettled(isbn_13, now) -> bool`, con il ricordo di un'ora;
- `stats(now) -> Vec<ProviderStats>` con i campi che il contratto elenca per `GET /lookup/stats`.

## Anna's Archive non conta
`was_unsettled` guarda solo le fonti visibili: un errore di Anna's non lo rende vero (test `a_hidden_source_failure_is_not_unsettled`). `stats` non elenca Anna's.

## Test
`tests/lookup_live.rs`, con fonti finte lente e veloci:
- `partial_returns_the_fast_source_and_pending_for_the_slow_one`;
- `partial_completes_and_then_serves_the_cache`;
- `two_callers_share_one_running_lookup` (le fonti finte contano le chiamate);
- `three_failures_pause_a_source_for_five_minutes`;
- `a_paused_source_answers_error_without_being_called`;
- `fresh_skips_the_pause`;
- `rate_limited_pauses_for_fifteen_minutes`;
- `a_success_after_the_pause_resets_the_count`;
- `stats_count_calls_found_empty_failed_and_time`;
- `was_unsettled_remembers_a_failed_source_for_an_hour`.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_live --test lookup_merge --test lookup_api` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
