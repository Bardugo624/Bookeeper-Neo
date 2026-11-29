Leggi prima `docs/forge/fase-13a/CONTRATTO.md`.

# Ricerca ISBN: i P3 del nucleo

## Cosa fare
La sezione «Nucleo» del contratto, punto per punto, ognuno con il suo test.

## Test
- In `lookup/text.rs`: `a_role_after_a_full_stop_goes`; `pages_with_a_thousands_separator`; `pages_with_pp`.
- `tests/lookup_national.rs`: `a_700_with_aut_among_several_codes_counts`; `a_creator_without_dates_loses_its_role`; `deeply_nested_xml_is_an_error` (anche in `lookup_loc.rs`).
- `tests/lookup_sbn.rs`: `a_broken_body_is_retried`; il test `an_sbn_error_is_reported_and_not_cached_as_not_found` riparato.
- `tests/lookup_live.rs`: `a_stale_search_does_not_overwrite_a_fresh_one`.

## Acceptance criteria
- `cargo test -p bookeeper-core --lib lookup` e `cargo test -p bookeeper-core --test lookup_sbn --test lookup_national --test lookup_loc --test lookup_live --test lookup_merge --test lookup_api` passano.
- `cargo clippy -p bookeeper-core --all-targets -- -D warnings` e `cargo fmt --check` passano.
