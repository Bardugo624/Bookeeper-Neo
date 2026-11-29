Leggi prima `docs/forge/fase-13a/CONTRATTO.md`.

# Computer: la nota senza fonti, niente «In attesa» che resta, richieste con pausa

## Cosa fare
I punti «La nota sopra il modulo», «In attesa che resta» e «Richieste che falliscono» della sezione «Computer: il modulo del libro» del contratto. I test che aspettavano «Dati trovati da: …» si aggiornano.

## Test
`isbnSources.test.tsx`:
- `the_notice_names_no_sources_when_the_box_shows`;
- `editing_the_isbn_drops_the_old_box`;
- `failing_polls_back_off_and_stop_after_ten`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/books` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
