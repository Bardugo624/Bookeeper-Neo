Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Barra laterale: il conteggio delle etichette in salvia

## Cosa fare
Il punto del contratto «Computer: la barra laterale» (fix 6).

## Test
`Sidebar.test.tsx`:
- `badge_tone_accent_uses_the_accent_class`;
- `badge_without_tone_stays_warn`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/shell src/modules/labels` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
