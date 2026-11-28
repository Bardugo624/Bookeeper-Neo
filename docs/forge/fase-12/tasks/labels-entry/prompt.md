Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Computer: da Libri alla pagina Etichette, via il dialogo vecchio

## File
- `apps/desktop/src/modules/books/SelectionBar.tsx`, `DetailToolbar.tsx` e `BookActions.test.tsx`.
- In `apps/desktop/src/modules/labels/`, i file vecchi da togliere: `LabelsDialog`, `SheetPreview` (con i CSS), `labelsModel.ts`, `useLabelsPdf.ts`, `labels.test.tsx`, `index.ts`.
- I testi in `labels.json` (it ed en).

## Cosa fare
- Nella barra della selezione, «Etichette» porta a `/labels?books=` con gli id scelti, nell'ordine della vista.
- Nel menu del libro, «Ristampa l'etichetta» porta a `/labels?books={id}`.
- Togli i file vecchi e le chiavi di `labels.json` che non usa più nessuno.
- Nessun altro file importa ancora `modules/labels/index.ts`.

## Test
- `BookActions.test.tsx`: `selection_bar_opens_the_labels_page_with_the_books` e `reprint_label_opens_the_labels_page_with_one_book`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop` passa tutto.
- `npm test -w @bookeeper/i18n` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
- `grep -r "LabelsDialog\|useLabelsPdf\|labelsModel" apps/desktop/src` non trova niente.
