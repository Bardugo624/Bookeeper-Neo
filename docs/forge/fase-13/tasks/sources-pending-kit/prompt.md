Leggi prima `docs/forge/fase-13/CONTRATTO.md`.

# Kit: la fonte «in attesa» nel riquadro Fonti

## Cosa fare
`SourceList` accetta lo stato `pending`: pallino vuoto con bordo `--bk-border-strong` che pulsa con l'opacità (da 1 a 0,45, 1,2 s), solo dentro `prefers-reduced-motion: no-preference`. Il testo lo passa chi usa il componente, come per gli altri stati.

## Test
`SourceList.test.tsx`: `pending_row_has_the_hollow_dot_and_its_label`; `pending_pulse_lives_inside_the_motion_query` (legge il CSS).

## Acceptance criteria
`npm test -w @bookeeper/ui` e `npm run typecheck -w @bookeeper/ui` passano.
