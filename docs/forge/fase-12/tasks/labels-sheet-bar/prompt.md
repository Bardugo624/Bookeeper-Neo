Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Computer: la barra del foglio con il misuratore e «Le hai stampate?»

## File
In `apps/desktop/src/modules/labels/`:
- `SheetBar.tsx` e `.module.css`;
- `sheetMath.ts` e `sheetMath.test.ts`;
- `labelsDevice.ts` e `labelsDevice.test.ts`;
- `SheetBar.test.tsx`;
- `LabelsPage.tsx`, per montare la barra.

I testi in `labels.json` (it ed en).

## Cosa fare
- `labelsDevice.ts`:
  - le preferenze del computer del contratto (`bookeeper.labels.device`), con try/catch;
  - un gancio `useLabelsDevice()` che dà formato, `nextCell` e spostamento, e permette di cambiarli.
- `sheetMath.ts`: funzioni pure.
  - `sheetPlan(format, nextCell, count)` → `{ used, sheets, lastSheetCells, free, from, to }`, con le formule del contratto.
  - `advanceNextCell(format, firstCell, count)`.
- `SheetBar` segue gli schizzi `01-coda.png` e `05-primo-uso.png`. È sospesa in fondo alla pagina.
  - Il formato è un `Select`: «Dorso · 38 × 21 mm · 65 per foglio» e gli altri due.
  - Il misuratore ha tre tratti, in un `meter` accessibile, con i testi della specifica: uno o più fogli, la legenda e «Ne mancano N per finire il foglio».
  - Il bottone primario «Anteprima» ha l'icona `printer`. Per ora chiama un `onPreview` che `labels-preview` collegherà.
- Lo stato «Le hai stampate?» (schizzo `03-stampate.png`):
  - `SheetBar` riceve il risultato di un salvataggio `{ fileName, count, firstCell, items }` e mostra la domanda al posto del misuratore;
  - «Sì, sono stampate» chiama `labelsPrinted` con i libri e i ripiani, avanza `nextCell`, mostra il toast «N etichette tolte dalla coda» e aggiorna la coda e il conteggio;
  - «Non ancora» torna al misuratore.
- Il movimento: la larghezza dei tratti cambia in `--bk-dur` `--bk-ease`. Con `prefers-reduced-motion` cambia di colpo.

## Nomi dei test
`packages/ui/src/caseCollisions.test.ts` vieta due file della stessa cartella con nomi che differiscono solo per le maiuscole. Oggi:
- `labelsPage.test.tsx` collide con `LabelsPage.tsx`: rinominalo `LabelsPage.test.tsx`;
- il test della barra si chiama `SheetBar.test.tsx`, non `sheetBar.test.tsx`.

Usa `git mv`. Il contenuto dei test non cambia per questo.

## Test
- `sheetMath.test.ts`:
  - `one_sheet_from_cell_25`: dorso, nextCell 25, 22 etichette → 46 di 65, ne mancano 19;
  - `several_sheets`: 319 etichette dalla casella 1 → 5 fogli, l'ultimo con 59;
  - `exactly_full_sheet_starts_a_new_one_next_time`;
  - `advance_wraps`.
- `labelsDevice.test.ts`: `defaults_when_storage_is_empty_or_broken` e `saves_format_next_cell_and_offset`.
- `SheetBar.test.tsx`:
  - `meter_follows_the_selection`;
  - `format_choice_is_remembered`;
  - `printed_yes_records_and_advances`;
  - `printed_not_yet_changes_nothing`.

## Acceptance criteria
- `npx vitest run src/caseCollisions.test.ts` in `packages/ui` passa.
- `npm test -w @bookeeper/desktop -- src/modules/labels` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
