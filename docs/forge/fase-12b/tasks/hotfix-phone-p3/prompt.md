Leggi prima `docs/forge/fase-12b/CONTRATTO.md`.

# Telefono: il carattere del kit e «Riprova» solo dove ha senso

## Cosa fare
La sezione «Telefono» del contratto.

## Test
`sessionRetry.test.tsx`:
- `undo_failure_does_not_offer_retry`;
- i test che ci sono passano.

## Acceptance criteria
`npm test -w @bookeeper/mobile` passa tutto, compreso `src/styles.test.ts`.
