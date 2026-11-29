Leggi prima `docs/forge/fase-12b/CONTRATTO.md`.

# Lettore: girare pagina mentre la ricerca è in corso

## Cosa fare
La sezione «Lettore» del contratto, nell'ordine: prima la misura dei compiti lunghi, poi la correzione in `search.ts`, poi i 40 giri dello scenario.

## Test
- `src/frame/search.test.ts` (nuovo):
  - `a_chapter_with_many_hits_breathes_between_batches` (una vista finta con 500 risultati in un capitolo: `breathe` viene chiamato più volte dentro il capitolo);
  - `results_keep_their_order_and_count`.
- e2e: `npm run test:e2e -w @bookeeper/reader` in Chromium; lo scenario `search` passa tre volte di fila.

## Acceptance criteria
- `npm test -w @bookeeper/reader` e `npm run typecheck -w @bookeeper/reader` passano.
- Il messaggio del commit riporta la misura: i compiti lunghi prima e dopo.
