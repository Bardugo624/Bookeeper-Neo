Leggi prima `docs/forge/fase-12a/CONTRATTO.md`.

# Telefono: il mirino senza colori letterali, il test di «Riprova» sul suggerimento giusto

## Cosa fare
La verifica dell'insieme della 12A fallisce in due punti della suite del telefono:
- **`src/styles.test.ts > modules/scan/Scan.module.css has no literal colors`:** il riquadro del mirino usa `rgb(255 255 255 / 0.9)`. Usa l'espressione del contratto, cioè `color-mix(in srgb, var(--bk-on-primary) 90%, transparent)`. Non aggiungere eccezioni alla regola.
- **`src/modules/scan/sessionRetry.test.tsx > retry_button_stays_after_a_row_label`:** il test aspetta «Inquadra il codice a barre sul retro del libro». Nella sessione il suggerimento ora è quello della sessione (`mscan.shelf.session.hint` o la chiave che `review-phone` ha usato). Il test deve aspettare quello, letto dalle traduzioni e non scritto a mano.

## Test
I due test qui sopra passano senza cambiare cosa provano.

## Acceptance criteria
`npm test -w @bookeeper/mobile` passa tutto.
