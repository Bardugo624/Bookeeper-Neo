Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Etichette: le preferenze del computer reggono senza localStorage

## Cosa fare
Il punto del contratto «Computer: le preferenze».

## Test
`labelsDevice.test.ts`: `blocked_storage_keeps_each_change_in_memory`. Con `setItem` che lancia: `setFormat('grande')`, poi `setNextCell(5, 'grande')`, e il formato resta `grande`.

## Acceptance criteria
`npm test -w @bookeeper/desktop -- src/modules/labels` passa.
