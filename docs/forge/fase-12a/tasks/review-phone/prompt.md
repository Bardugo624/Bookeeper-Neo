Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Telefono: la conferma a scheda, la collocazione in testa e il mirino chiaro

## Cosa fare
I punti della sezione «Telefono» del contratto:
- la conferma a scheda (8c);
- l'intestazione con la collocazione;
- i due suggerimenti della fotocamera;
- il riquadro del mirino;
- via `.kicker` (8f).

Il punto «Dopo un errore di rete» è del compito `review-phone-retry`.

## Test
`shelfLabels.test.tsx`:
- `moved_book_feedback_is_a_card_with_the_old_place_struck`;
- `session_header_starts_with_the_location`;
- `fill_session_hint_mentions_the_label`.

## Acceptance criteria
- `npm test -w @bookeeper/mobile -- src/modules/scan` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/mobile` passa.
