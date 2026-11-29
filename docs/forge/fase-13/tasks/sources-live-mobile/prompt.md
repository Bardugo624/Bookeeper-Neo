Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Telefono: il riquadro Fonti si riempie man mano

## Cosa fare
I punti «I nomi delle fonti nuove» e «Man mano» della sezione «Computer e telefono» del contratto, nel foglio del risultato (`ResultSheet.tsx`, `useIsbnLookup.ts`).
- Il foglio mostra il libro appena arriva il primo `metadata`; le fonti ancora in corso restano «In attesa» e poi prendono il loro esito.
- Mentre riempi un ripiano (`shelfFlow.ts`) la ricerca aspetta la fine come oggi.
- Gli attrezzi di prova che rispondono al resoconto si aggiornano; i test che ci sono passano senza cambiare le attese.

## Test
Un file nuovo `sourcesLive.test.tsx`:
- `pending_sources_show_waiting_then_their_outcome`;
- `the_sheet_shows_the_book_on_the_first_metadata`;
- `an_old_server_without_complete_stops_after_one_call`;
- `closing_the_sheet_stops_the_polling`;
- `new_sources_have_their_names`.

## Acceptance criteria
- `npm test -w @bookeeper/mobile` passa tutto.
- `npm test -w @bookeeper/i18n` e `npm run typecheck -w @bookeeper/mobile` passano.
