Leggi prima `docs/forge/fase-13a/CONTRATTO.md`.

# Computer: i tag suggeriti da premere e il menu «Altre versioni»

## Cosa fare
I punti «Tag suggeriti» e «Altre versioni» della sezione «Computer: il modulo del libro» del contratto. Se al `Menu` del kit manca qualcosa (icona della voce, larghezza massima, testo secondario), aggiungilo al kit senza cambiare gli usi di oggi.

## Test
- `BookChoices.test.tsx`: `suggested_tags_are_buttons_with_a_plus_and_a_border` (legge il CSS: altezza minima 24 px, bordo, stato al passaggio); `the_version_in_use_has_the_check`.
- `Menu.test.tsx`: i test di oggi passano; uno nuovo per quello che aggiungi.

## Acceptance criteria
- `npm test -w @bookeeper/ui` e `npm test -w @bookeeper/desktop -- src/modules/books` passano.
- `npm run typecheck` passa per i due pacchetti.
