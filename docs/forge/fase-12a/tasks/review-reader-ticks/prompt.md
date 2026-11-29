Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Lettore: le tacche dei capitoli sporgono di nuovo

## Cosa fare
Il punto «Lettore» del contratto. Il movimento resta solo su `transform` e `opacity`, dentro `prefers-reduced-motion: no-preference`.

## Test
`cssRules.test.ts`:
- `rail_does_not_clip_the_ticks`;
- `fill_clip_has_the_radius`.

## Acceptance criteria
- `npm test -w @bookeeper/reader` passa.
- `npm run typecheck -w @bookeeper/reader` passa.
