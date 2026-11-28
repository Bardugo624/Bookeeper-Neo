Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Etichette: «code» nella query anche in OpenAPI, il test del vecchio indirizzo

## Cosa fare
I due punti della sezione «Nucleo e API» del contratto. Rigenera `openapi.json` e `schema.d.ts` con i comandi del contratto della fase 12.

## Test
- `tests/labels_api.rs`:
  - `route_returns_a_pdf_with_the_skipped_count`, rifatto come dice il contratto;
  - `resolve_code_is_a_query_parameter`, che legge il documento OpenAPI servito dal server.

## Acceptance criteria
- `cargo test -p bookeeper-core --test labels_api --test openapi_errors` passa.
- `cargo test -p bookeeper-core --test openapi -- --include-ignored` passa.
- `npm test -w @bookeeper/api` e `npm run typecheck -w @bookeeper/api` passano.
