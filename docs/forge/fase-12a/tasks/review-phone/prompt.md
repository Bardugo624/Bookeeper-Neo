Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Telefono: la conferma a scheda, la collocazione in testa e il mirino chiaro

## Cosa fare
I punti della sezione «Telefono» del contratto:
- la conferma a scheda (8c), solo per le etichette: il risultato del posizionamento (`shelfFlow.ts`, `shelfReducer.ts`) dice se viene da un'etichetta;
- l'intestazione con la collocazione;
- il suggerimento della fotocamera nella sessione, passato a `CameraView` (quello di `/scan` non cambia);
- il riquadro del mirino;
- via `.kicker` (8f).

Il punto «Dopo un errore di rete» è del compito `review-phone-retry`.

## Test
`shelfLabels.test.tsx`:
- `moved_book_feedback_is_a_card_with_the_old_place_struck`;
- `session_header_starts_with_the_location`;
- `fill_session_hint_mentions_the_label`;
- `barcode_here_keeps_the_plain_line` (un codice a barre di un libro già lì dice ancora «… è già qui · posto 1»).

I test che ci sono, `ShelfSession.test.tsx` compreso, passano senza cambiare le attese.

## Acceptance criteria
- `npm test -w @bookeeper/mobile -- src/modules/scan` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/mobile` passa.
