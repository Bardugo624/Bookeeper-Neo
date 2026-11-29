Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Etichette: la barra del foglio ferma in fondo, il misuratore scuro e «Le hai stampate?»

## Cosa fare
I punti del contratto, sezione «Computer: la pagina»:
- la barra del foglio (fix 1);
- il misuratore nel tema scuro;
- «Le hai stampate?» (8b);
- il testo del salvataggio al singolare (8d);
- la regola morta `.barSlot`.

## Test
`SheetBar.test.tsx`:
- `saved_state_shows_the_file_tile_and_the_check`;
- `saved_text_has_a_singular`;
- `bar_sits_in_a_sticky_footer` (legge le regole dal file CSS: il piede ha `position: sticky`, `bottom: 0` e lo sfondo `--bk-bg`).

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
