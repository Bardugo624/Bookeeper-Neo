Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Ricerca ISBN: «partial», «complete» e il rendimento nell'API

## Cosa fare
La sezione «API» del contratto: `partial` e `complete` sul resoconto, `GET /lookup/stats`, il client TS, e i file generati.

## Test
- `tests/lookup_api.rs`:
  - `report_without_partial_is_complete`;
  - `partial_report_carries_pending_and_complete_false`;
  - `stats_list_the_visible_sources_in_order`;
  - `guests_cannot_read_stats`;
  - i test di oggi passano.
- `packages/api/src/resources.test.ts`: `lookupIsbnReport` manda `partial=true` quando chiesto; `lookupStats` chiama l'indirizzo giusto.

## Acceptance criteria
- `cargo test -p bookeeper-core --test lookup_api --test openapi_errors` passa.
- `cargo test -p bookeeper-core --test openapi -- --include-ignored` passa con lo snapshot rigenerato.
- `npm test -w @bookeeper/api` e `npm run typecheck -w @bookeeper/api` passano.
