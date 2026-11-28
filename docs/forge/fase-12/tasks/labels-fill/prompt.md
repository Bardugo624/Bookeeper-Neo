Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Telefono: riempire un ripiano partendo dalla sua etichetta

## File
In `apps/mobile/src/modules/scan/`:
- `ShelfScanPage.tsx`, `useShelfSession.ts`, `shelfFlow.ts`, `shelfReducer.ts`, `SessionFeedback.tsx`;
- `ShelfSession.test.tsx` e il nuovo `shelfLabels.test.tsx`.

I testi in `mscan.json` (it ed en).

## Cosa fare
- `/scan/shelf?shelf={id}&row={n}`:
  - se il mobile esiste e il ripiano è fra 1 e `rows`, la sessione comincia su quel ripiano e salta `ShelfPicker`;
  - altrimenti si apre la scelta come oggi.
- Nella sessione, un codice di etichetta si risolve con `resolveLabel`:
  - un libro si mette sul ripiano con `placeBook(id, { shelf_id, row_index })`, una funzione nuova di `shelfFlow.ts` accanto a `placeScanned`;
  - gli esiti sono gli stessi (qui, spostato, messo, pieno);
  - «Annulla l'ultimo» funziona anche qui.
- Per un libro spostato, la conferma dice «{titolo} · {da} → {a} · l'etichetta va rifatta», con la collocazione vecchia barrata (schizzo `08-telefono.png`, a destra).
- Un'etichetta di ripiano nella sessione dà «È l'etichetta di un ripiano: finisci prima questo.»

## Test
- `shelfLabels.test.tsx`:
  - `query_starts_the_session_on_that_row`;
  - `bad_query_falls_back_to_the_picker`;
  - `book_label_places_the_book_on_the_row`;
  - `moved_book_says_the_label_needs_reprinting`;
  - `row_label_in_a_session_warns`;
  - `undo_reverts_a_label_placement`.
- `ShelfSession.test.tsx`: i test di oggi passano.

## Acceptance criteria
- `npm test -w @bookeeper/mobile -- src/modules/scan` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/mobile` passa.
