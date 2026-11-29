Leggi prima `docs/forge/fase-12b/CONTRATTO.md`.

# Etichette: raggi del kit, niente colori animati, l'uscita delle righe stampate

## Cosa fare
La sezione «Etichette sul computer» del contratto, compresa la riga sul misuratore in «Motion» di `DESIGN.md`.

## Test
`LabelsPage.test.tsx`:
- `printed_rows_fade_out_before_leaving`;
- `reduced_motion_removes_printed_rows_at_once`;
- `unit_cards_do_not_animate_colours` (legge le regole dal file CSS).

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
