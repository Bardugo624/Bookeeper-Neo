Leggi prima `docs/forge/fase-16/CONTRATTO.md` e lo stato `06-stampe.png`.

# Computer: «Stampe fatte» e «Ristampa questo lotto»

## Cosa fare
In `apps/desktop/src/modules/labels/`:
- **Le due schede** «Da stampare · 23» e «Stampe fatte» (`PillTabs` del kit), con `?tab=history` nell'indirizzo. Il filtro per mobile, la lista e la barra stanno solo nella prima.
- **`HistoryList.tsx`:** le righe della specifica, il lotto in attesa in cima con «Rispondi» (riporta alla prima scheda, con la domanda aperta e il fuoco lì), il menu «···» con «Apri il PDF di allora» e, dove `can_undo`, «Annulla la conferma». Vuota, caricamento ed errore. A 960×600 le righe vanno a capo senza sovrapporsi.
- **Le etichette scelte** passano a `POST /labels/entries`: `?books=` e `?batch=`. Un gruppo solo, nell'ordine del server, con libri, ripiani e mobili insieme; un gancio solo per tutte le scelte, pronto anche per `?shelf=`, che arriva col compito dopo.
  - In cima: «Scelti da Libri · 3», «Stampa del 14 novembre · 63», con ✕ per tornare.
  - Se manca qualcosa: «2 etichette non si possono più rifare: i libri o i ripiani non ci sono più.»
  - `labelsBooks` resta nel client, ma la pagina non la usa più.

## Test
- `HistoryList.test.tsx`: `rows_say_when_who_and_which_cells`; `the_waiting_one_leads_to_the_question`; `only_the_last_can_be_undone`; `the_old_pdf_opens`; `empty_and_error`.
- `LabelsPage.test.tsx`: `reprinting_a_batch_keeps_its_order_and_counts_the_missing`; `the_tab_is_in_the_address`; `picked_books_still_work`.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
