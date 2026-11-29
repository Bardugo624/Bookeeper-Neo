Leggi prima `docs/forge/fase-13a/CONTRATTO.md`.

# Kit: il pallino «In attesa» si vede

## Cosa fare
La sezione «Kit: il riquadro «Fonti»» del contratto.

## Test
`SourceList.test.tsx` (leggono il CSS): `pending_ring_uses_text_faint`; `pending_pulse_matches_the_kit` (1400ms, `var(--bk-ease)`, `alternate`, fotogrammi dentro la condizione sul movimento).

## Acceptance criteria
`npm test -w @bookeeper/ui` e `npm run typecheck -w @bookeeper/ui` passano.
