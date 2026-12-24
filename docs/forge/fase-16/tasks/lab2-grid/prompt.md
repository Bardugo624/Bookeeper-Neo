Leggi prima `docs/forge/fase-16/CONTRATTO.md` e gli stati `02-foglio.png` e `04-da-rifare.png`.

# Computer: il foglio disegnato e le sue parole

## Cosa fare
In `apps/desktop/src/modules/labels/`:
- **`SheetGrid`**, come nel contratto: una fermata sola di Tab, frecce, Inizio e Fine per muoversi, Invio o Spazio per scegliere. Le frecce spostano solo il fuoco. Il segno del fuoco si distingue dal contorno della prima casella e da quello «da rifare», anche sulla casella che li ha tutti e due. Gli stati `mine` e `redo` servono al compito `lab2-question`: disegnali adesso; `redo` non è solo un colore.
- **La geometria** (`A4`, `GRID`) si sposta in `sheetMath.ts`.
- **Le parole del misuratore**, in funzioni pure di `sheetMath.ts` che danno la chiave del testo e i suoi valori, con i testi in `labels.json`: uno, due e più fogli, con e senza foglio iniziato, come nella specifica. Le usano la barra (`lab2-sheet`) e la domanda (`lab2-question`): qui la barra non si tocca.
- **L'anteprima** usa `SheetGrid` e le parole nuove.
  - Le caselle libere si vedono senza passarci sopra.
  - «Si comincia da qui» non copre l'etichetta sotto, nella prima riga.
  - Sul foglio 2 e oltre il selettore della prima casella e il suo aiuto non ci sono; «Foglio 2 di 2» compare una volta.
  - «mano.» non resta sola sull'ultima riga.
- Dove si salva la casella non cambia qui: lo fa `lab2-sheet`.

## Test
- `sheetMath.test.ts`: le parole per ogni caso della specifica, compreso «30–44 sul foglio iniziato, 1–8 su un foglio nuovo».
- `SheetGrid.test.tsx`: `one_tab_stop`; `arrows_move_without_choosing`; `enter_chooses`; ai bordi le frecce si fermano; una casella `disabled` non si sceglie.
- `preview.test.tsx`: `later_sheets_do_not_talk_about_the_first_cell`.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
