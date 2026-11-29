Leggi prima `docs/forge/fase-12b/CONTRATTO.md`.

# Kit: il dialogo largo per l'anteprima delle etichette

## Cosa fare
La sezione «Kit: il dialogo largo» del contratto.

## Test
- `Dialog.test.tsx`: `xl_size_sets_the_wide_class`.
- I test dell'anteprima che ci sono passano.

## Acceptance criteria
- `npm test -w @bookeeper/ui` e `npm test -w @bookeeper/desktop -- src/modules/labels src/kit` passano.
- `npm run typecheck -w @bookeeper/ui` e `npm run typecheck -w @bookeeper/desktop` passano.
