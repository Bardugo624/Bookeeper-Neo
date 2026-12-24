Leggi prima `docs/forge/fase-16/CONTRATTO.md` e gli stati `03-domanda.png` e `04-da-rifare.png`.

# Computer: la domanda che resta

## Cosa fare
In `apps/desktop/src/modules/labels/`:
- **`useBatches`**, come nel contratto.
- **«Crea il PDF»** nell'anteprima: crea il lotto, prende il suo PDF, apre la finestra di salvataggio.
  - Finestra annullata → butta il lotto, l'anteprima resta aperta.
  - Errore dopo la creazione → il lotto resta in attesa; chiude l'anteprima e mostra la domanda con l'errore.
  - 409 `labels_pending` → chiude l'anteprima, rilegge i lotti e mostra la domanda.
- **La domanda**, al posto del misuratore, con i testi della specifica: chi e quando, le caselle, «Apri il PDF» (con la calibrazione di questo computer, `platform.openFile`), «Sì, tutte», «Sì, ma alcune da rifare», «Non ancora», e nel menu «Non le stampo più». Il componente sta in `PendingQuestion.tsx`; `Asked` se ne va da `SheetBar.tsx`.
- **«Non ancora»** e la riga «Un PDF aspetta una risposta · 20 etichette · Rispondi» sopra il misuratore, ricordata per quel lotto su quel computer. Con un lotto in attesa «Anteprima» riporta alla domanda.
- **`RedoDialog.tsx`:** il PDF del lotto disegnato con `renderPdfPage` e sopra `SheetGrid`; si toccano le etichette uscite male. «Tutto questo foglio», «Questo foglio non è uscito», l'elenco «Da rifare», i bottoni della specifica. Il segno «da rifare» non è solo un colore. Oltre 100 voci l'elenco non rallenta il dialogo.
- **«Annulla»** nel messaggio di conferma. Se è troppo tardi (409), lo dice.
- **Due computer:** 409 `labels_answered` → «Ha già risposto {nome}» (o «Qualcuno ha già risposto»), e la pagina si aggiorna.
- **Fuoco e annunci:** dopo il salvataggio il fuoco va alla domanda, che è annunciata; dopo la risposta alla lista, o al titolo se la coda è vuota. Chi apre la pagina con un lotto già in attesa non perde il fuoco.
- La domanda c'è anche con la coda vuota, e nella barra stretta ha il testo sopra e le risposte sotto.
- Le righe stampate escono in dissolvenza come oggi; quelle da rifare restano.

## Test
- `PendingQuestion.test.tsx`: `the_question_is_still_there_after_leaving_the_page`; `not_yet_keeps_only_the_line`; `preview_asks_first_when_a_pdf_waits`; `yes_empties_the_queue_and_moves_the_sheet`; `undo_brings_the_question_back`; `someone_else_answered`; `throwing_it_away_changes_nothing_else`; `the_pdf_opens_with_this_computers_offset`; `the_question_shows_with_an_empty_queue`; `focus_goes_to_the_question_after_saving`.
- `RedoDialog.test.tsx`: `picked_cells_are_sent_as_positions` (anche sul secondo foglio e con la prima casella > 1); `a_sheet_that_did_not_come_out`; `none_is_good`; `keyboard_only`.
- `preview.test.tsx`: `cancelling_the_save_discards_the_batch`; `a_failed_save_leaves_the_question`.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
