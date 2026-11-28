Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Etichette: la coda vuota con il foglio avviato, «nuovo numero» su una riga

## Cosa fare
I punti del contratto, sezione «Computer: la pagina»:
- la coda vuota (fix 4), con il nuovo `StartedSheet`;
- «nuovo numero» su una riga (fix 5);
- «Calibra la stampante» `secondary` (8a);
- il suggerimento con il mobile scelto (8e);
- via l'interfaccia `LabelsSelection`.

## Test
`LabelsPage.test.tsx`:
- `empty_queue_shows_the_started_sheet`, con `nextCell` 47 su dorso: la riga dice «restano 19 caselle» e «dalla 47»;
- `empty_queue_without_a_started_sheet_has_no_line`;
- `filtered_hint_names_the_unit`;
- `calibrate_is_a_secondary_button`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
