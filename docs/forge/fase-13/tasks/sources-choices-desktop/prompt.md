Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Computer: altre versioni, tag suggeriti e genere suggerito

## Cosa fare
I punti «Altre versioni», «Tag suggeriti» e «Genere suggerito» della sezione «Computer e telefono» del contratto, nel modulo del libro (`BookFormFields.tsx` e dintorni).
- Componenti nuovi piccoli: `FieldChoices.tsx` (il bottone con il `Menu`), `SuggestedTags.tsx`, e la funzione pura `deweyGenre(dewey)` che restituisce la chiave di traduzione.
- Tutto con i componenti e i token del kit (`Button`, `Menu`, `Tag`): nessun colore nuovo.
- I suggerimenti compaiono solo dopo una ricerca ISBN, non quando si modifica un libro che c'è già.

## Test
Un file nuovo `BookChoices.test.tsx`:
- `a_field_with_alternatives_offers_other_versions`;
- `choosing_a_version_writes_the_field`;
- `fields_without_alternatives_show_nothing`;
- `suggested_subjects_become_tags_and_leave_the_list`;
- `at_most_five_suggested_tags`;
- `dewey_823_suggests_narrativa` e `dewey_741_suggests_fumetti`, `dewey_510_suggests_scienze`;
- `the_genre_suggestion_hides_once_the_genre_is_set`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/books` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/desktop` passa.
