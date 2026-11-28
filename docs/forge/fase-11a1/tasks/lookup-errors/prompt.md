Leggi prima `docs/forge/fase-11a1/CONTRATTO.md`.

# Ricerca ISBN: un errore della fonte non è «nessun dato»

## File
`crates/bookeeper-core/src/lookup/sbn.rs`, `crates/bookeeper-core/src/lookup/loc.rs`, `crates/bookeeper-core/tests/lookup_sbn.rs`, `crates/bookeeper-core/tests/lookup_loc.rs`.

## Cosa fare
- In `sbn::parse` e `loc::parse`, gli errori del contratto restituiscono `Err(ProviderError(..))` e non `Ok(None)`.
- `natural_name` di `loc.rs` segue il contratto.

## Test
- `lookup_sbn.rs`:
  - `an_error_reply_is_an_error_not_empty`, con il corpo esatto della richiesta;
  - `no_records_is_still_empty`.
- `lookup_loc.rs`:
  - `sru_diagnostics_are_an_error`, con un corpo SRU che ha `zs:diagnostics` e `diag:diagnostic`;
  - `zero_records_is_still_empty`;
  - `names_drop_the_trailing_full_stop` («Austen, Jane.» → «Jane Austen», «Banks, Iain M.» → «Iain M. Banks»).
- Un test con un server finto (come quelli che ci sono già in `lookup_sbn.rs`) dove SBN risponde con l'errore: il resoconto dà `sbn` in `error`, e la ricerca dopo richiama SBN, perché il «non trovato» non è in memoria.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_sbn --test lookup_loc --test lookup_api` passa.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
