Leggi prima `docs/forge/fase-14c/CONTRATTO.md`.

# P3: computer, altre versioni degli autori, etichette e menu nel dialogo

## Cosa fare

1. **`apps/desktop/src/modules/books/FieldChoices.tsx:52`:** per gli autori, la spunta di «Altre versioni» confronta il valore senza togliere le voci vuote. Dopo «Aggiungi autore», la voce in uso non ha più la spunta. Il confronto ignora le voci vuote e gli spazi ai lati.
2. **`apps/desktop/src/modules/labels/LabelsPage.tsx:83`:** se si cambia il filtro «Mobile» mentre c'è la domanda «Le hai stampate?», le righe nascoste dal filtro sfumano come se fossero state stampate. La dissolvenza tocca solo le righe che escono perché stampate (dopo «Sì, sono stampate»), non quelle che il filtro nasconde.
3. **Il menu «Altre versioni»,** aperto in fondo al dialogo, copre i bottoni «Salva».
   - Il `Menu` del kit (`packages/ui/src/overlays/Menu.tsx`) riceve la prop facoltativa `collisionBoundary` e la passa a `DropdownMenu.Content` di Radix.
   - `FieldChoices` gli passa il corpo del dialogo, così il menu si apre verso l'alto quando sotto non c'è spazio.
   - Senza la prop, il `Menu` fa come oggi.

## Test

- In `apps/desktop/src/modules/books/BookChoices.test.tsx`:
  - `the_used_author_keeps_its_check_after_add_author`;
  - `the_versions_menu_gets_the_dialog_body_as_boundary`.
- In `apps/desktop/src/modules/labels/LabelsPage.test.tsx`: `changing_the_filter_does_not_fade_rows`.
- In `packages/ui/src/overlays/Menu.test.tsx`: `collision_boundary_is_passed_to_the_content`.

## Acceptance criteria

- `npm test -w @bookeeper/desktop` e `npm test -w @bookeeper/ui` passano.
- `npm run typecheck -w @bookeeper/desktop -w @bookeeper/ui` passa.
