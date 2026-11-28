Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Lettore: 100% all'ultima pagina, la barra arrotondata e Times

## File
In `packages/reader/src/`:
- `ui/view/format.ts` e `format.test.ts`;
- `ui/view/BottomBar.tsx`;
- `app/ReaderScreen.tsx`;
- `ui/view/ProgressSlider.tsx` e `.module.css`;
- `frame/fallbackFont.ts` e `fallbackFont.test.ts`;
- `cssRules.test.ts`.

## Cosa fare
I tre punti «Lettore» della sezione «Hotfix» del contratto.
- Chi sa che si è sull'ultima pagina (`ReaderScreen`) lo passa a chi scrive la percentuale. `formatPercent` riceve questa informazione e non indovina dai numeri.
- La barra resta animata solo con `transform` e `opacity`, dentro `prefers-reduced-motion: no-preference`.

## Test
- `format.test.ts`:
  - `last_page_reads_100`;
  - `before_the_end_never_100`.
- `fallbackFont.test.ts`: `times_new_roman_counts_as_a_named_family`.
- `cssRules.test.ts`: `progress_fill_has_no_radius_of_its_own`, che legge le regole dal file CSS.

## Acceptance criteria
- `npm test -w @bookeeper/reader` passa.
- `npm run typecheck -w @bookeeper/reader` passa.
