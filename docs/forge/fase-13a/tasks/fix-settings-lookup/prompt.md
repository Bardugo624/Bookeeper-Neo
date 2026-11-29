Leggi prima `docs/forge/fase-13a/CONTRATTO.md`.

# Impostazioni: «Fonti ISBN» visibile, ordinata e con gli stati del kit

## Cosa fare
La sezione «Impostazioni: «Fonti ISBN»» del contratto.

## Test
`sections/lookup/lookupStats.test.tsx`:
- `the_section_shows_on_every_platform`;
- `guests_do_not_see_the_section`;
- `states_are_kit_tags` (ok, warn, neutral);
- `numbers_are_right_aligned`;
- `loading_shows_three_line_skeletons`;
- `all_seven_sources_have_names`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/settings` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
