Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Computer: il riquadro Fonti si riempie man mano

## Cosa fare
I punti «I nomi delle fonti nuove», «Man mano» e «Il modulo del computer» della sezione «Computer e telefono» del contratto.
- La ricerca chiede `partial: true` e richiede finché `complete` è vero. Se la persona chiude il dialogo o cambia ISBN, smette.
- I test e gli attrezzi di prova che rispondono al resoconto (`writeKit.ts` e gli altri) si aggiornano.

## Test
`isbnSources.test.tsx`:
- `pending_sources_show_waiting_then_their_outcome`;
- `the_form_fills_on_the_first_metadata`;
- `later_arrivals_fill_only_untouched_empty_fields`;
- `an_old_server_without_complete_stops_after_one_call`;
- `closing_the_dialog_stops_the_polling`;
- `new_sources_have_their_names` (dnb, bnf, bne).

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/books` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
