Leggi prima `docs/forge/fase-16/CONTRATTO.md` e gli stati `02-foglio.png` e `07-finestra-stretta.png`.

# Computer: il foglio che hai in mano

## Cosa fare
In `apps/desktop/src/modules/labels/`:
- **`useLabelSheets`** e il passaggio da `localStorage`, come nel contratto. Il formato e la calibrazione restano in `labelsDevice.ts`. Se il salvataggio fallisce, il valore torna quello di prima e l'errore si vede.
- **«Cambia foglio»** accanto al conteggio: un `Popover` del kit, come nel disegno, con `SheetGrid` (di `lab2-grid`) in piccolo. «Ultima modifica» tace se nessuno ha mai scelto.
- **L'anteprima** legge e salva la casella col foglio condiviso, appena scelta: «Annulla» non la butta.
- **La barra** usa le parole di `sheetMath.ts` (di `lab2-grid`).
- **La barra stretta:** una container query sulla barra, non sulla finestra. Sotto la soglia, formato e «Anteprima» su una riga e il misuratore sotto, a tutta larghezza. A 960×600 nessun testo si sovrappone, in italiano e in inglese.
- Il movimento del misuratore dentro `prefers-reduced-motion: no-preference`.
- `StartedSheet` legge il foglio condiviso.
- `GET /labels/sheets` che risponde 404 → il messaggio del server vecchio.

## Test
- `useLabelSheets.test.tsx`: `the_first_visit_hands_over_the_started_sheet`; `a_sheet_already_shared_wins`; `a_failed_save_goes_back`.
- `preview.test.tsx`: `cancel_keeps_the_chosen_cell`.
- `SheetBar.test.tsx`: `the_sheet_can_be_changed_from_the_bar`; `a_new_sheet_starts_at_one`.

## Verifica a occhio
Prova la barra a 960×600 e a 1280×800 con Chromium (Playwright è già installato in globale; non eseguire `playwright install`). Se non riesci ad avviare l'app, dillo nel rapporto invece di dare per buona la vista.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
