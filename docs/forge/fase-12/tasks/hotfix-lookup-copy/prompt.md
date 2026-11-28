Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Ricerca ISBN: il «non trovato» dice se una fonte non ha risposto

## File
- `apps/desktop/src/modules/books/LookupNotice.tsx` e `isbnSources.test.tsx`.
- `apps/mobile/src/modules/scan/NoneBody.tsx`, `ResultSheet.tsx` (che passa a `NoneBody` lo stato delle fonti) e `result.test.tsx`.
- I testi in `books.json` e `mscan.json` (it ed en).

## Cosa fare
I testi del punto «Ricerca ISBN, il testo del «non trovato»» del contratto. Si sceglie dagli stati delle fonti che il resoconto ha già.

## Test
- `isbnSources.test.tsx`:
  - `not_found_with_a_failed_source_says_to_retry_later`;
  - `not_found_with_every_source_answered`.
- `result.test.tsx`: gli stessi due casi sul telefono.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/books` passa.
- `npm test -w @bookeeper/mobile -- src/modules/scan` passa.
- `npm test -w @bookeeper/i18n` passa.
- `npm run typecheck` passa per le due app.
