Leggi prima `docs/forge/fase-16/CONTRATTO.md`.

# Computer: le rifiniture della calibrazione e l'icona

## Cosa fare
- `CalibrateDialog`: largo come nel disegno `docs/superpowers/specs/2026-11-28-etichette/07-calibra.png` (circa 660 px), con le misure che il kit offre già (`Dialog size`). A 960×600 sta nella finestra e i bottoni si raggiungono.
- «controluce.» resta sola sull'ultima riga del passo 2: usa `text-wrap: pretty` o `balance`, senza spezzare il testo a mano.
- Nel menu del libro (`books/DetailToolbar.tsx`) «Ristampa l'etichetta» usa l'icona `tags`, non `grid`.
- Non toccare i testi: `labels.json` è di altri compiti.

## Test
- `BookActions.test.tsx`: il menu del libro porta ancora a `/labels?books=…`.
- I test di `CalibrateDialog` in `preview.test.tsx` passano senza cambiarli.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/modules/books/BookActions.test.tsx src/kit/styles.test.ts && npm run typecheck` passa.
