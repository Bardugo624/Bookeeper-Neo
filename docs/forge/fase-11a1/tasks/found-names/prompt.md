Leggi prima `docs/forge/fase-11a1/CONTRATTO.md`.

# Computer: la nota «Dati trovati da» con i nomi delle fonti

## File
`apps/desktop/src/modules/books/LookupNotice.tsx` e `apps/desktop/src/modules/books/isbnSources.test.tsx`.

## Cosa fare
Oggi la nota dice «Dati trovati da: Open Library, loc», perché la tabella `PROVIDERS` non conosce `sbn` e `loc`. La nota deve usare gli stessi nomi del riquadro «Fonti», cioè le chiavi `books.lookup.sources.names.*`:
- «SBN (catalogo nazionale)»;
- «Google Books»;
- «Open Library»;
- «Library of Congress».

Anna's Archive resta «Anna's Archive». Un id che non ha nome resta com'è.

## Test
`isbnSources.test.tsx`: `found_notice_names_sbn_and_loc`, con una risposta trovata da `sbn` e `loc`. La nota dice «SBN (catalogo nazionale), Library of Congress» e non contiene `loc`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/books` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
