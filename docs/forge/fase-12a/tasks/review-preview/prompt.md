Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Etichette: il foglio intero e bianco nell'anteprima, il disegno della calibrazione

## Cosa fare
I punti del contratto, sezione «Computer: l'anteprima e la calibrazione»:
- il foglio dimensionato sull'altezza (fix 2);
- dove sta «Si comincia da qui» (fix 3);
- la carta bianca e le caselle usate (fix 7);
- l'errore dell'anteprima che resta;
- il disegno della calibrazione a due strati;
- `PreviewDialog.module.css` in `literalOk` di `apps/desktop/src/kit/styles.test.ts`.

## Test
`preview.test.tsx`:
- `start_tag_stays_on_the_sheet_in_the_first_row_and_column` (casella 1: l'etichetta è sotto e a sinistra);
- `start_tag_in_the_left_half_anchors_left` (casella 2 di dorso: si appoggia a sinistra);
- `a_failed_fetch_keeps_retry_after_an_old_draw`;
- `sheet_is_sized_by_height_and_white` (legge le regole dal file CSS).

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels src/kit` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
