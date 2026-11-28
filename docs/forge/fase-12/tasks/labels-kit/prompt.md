Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Etichette: le icone nuove e le voci nascoste della barra laterale

## File
`packages/ui/src/base/Icon.tsx` e `Icon.test.tsx`; `apps/desktop/src/app/types.ts`; `apps/desktop/src/shell/Sidebar.tsx` e `Sidebar.test.tsx`.

## Cosa fare
- Aggiungi al kit le icone `tags`, `printer`, `ruler`, `file`, `minus` e `arrowRight`.
  - Hanno il disegno di Lucide (tags, printer, ruler, file, minus, arrow-right) e lo stesso tratto delle altre.
- `NavItem.useVisible?: () => boolean`:
  - la barra laterale chiama il gancio una volta per voce, come `useBadge`;
  - quando restituisce `false` la voce non si mostra;
  - senza il gancio la voce c'è sempre.

## Test
- `Icon.test.tsx`: le sei icone nuove si disegnano.
- `Sidebar.test.tsx`: `hides_an_item_whose_useVisible_is_false` e `shows_items_without_useVisible`.

## Acceptance criteria
- `npm test -w @bookeeper/ui` e `npm test -w @bookeeper/desktop -- src/shell` passano.
- `npm run typecheck -w @bookeeper/ui` e `npm run typecheck -w @bookeeper/desktop` passano.
