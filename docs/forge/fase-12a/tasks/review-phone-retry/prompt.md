Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Telefono: «Riprova» resta dopo un'etichetta di ripiano

## Cosa fare
Il punto «Dopo un errore di rete» della sezione «Telefono» del contratto. L'azione `row-label` non toglie la possibilità di riprovare il codice fallito.

## Test
`shelfReducer.test.ts`: `row_label_after_a_failure_keeps_retry`. Un `BK:1` fallisce per la rete, poi si legge `SH:1.2`: `failed` resta e l'avviso compare.

## Acceptance criteria
`npm test -w @bookeeper/mobile -- src/modules/scan` passa.
