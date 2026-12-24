Leggi prima `docs/forge/fase-16/CONTRATTO.md` e lo stato `08-mobile-telefono.png`.

# Telefono: l'etichetta del mobile

## Cosa fare
In `apps/mobile/src/modules/scan/`:
- `labelCode` riconosce `SH:12`, con la stessa espressione del nucleo. Le altre forme non cambiano.
- `RowSheet` mostra il mobile: numero, nome, «Soggiorno · 6 ripiani · 142 libri», «Apri il mobile» (`/shelves/{id}`) e, per chi può modificare, «Riempi un ripiano» coi numeri, che portano a `/scan/shelf?shelf={id}&row={n}`.
  - Fino a 12 ripiani, su più righe. Ogni bottone è alto almeno 44 px e si chiama «Riempi il ripiano 3».
- Un codice che non esiste: «Nessun mobile con questo numero.»
- Mentre si riempie un ripiano, l'etichetta di un mobile risponde come quella di un altro ripiano.
- I testi in `mscan.json`, it ed en.

## Test
- `isbn.test.ts`: `SH:12` sì; `SH:0`, `SH:012`, `SH:12.` no.
- `labelScan.test.tsx`: `a_cabinet_label_opens_the_cabinet`; `guests_cannot_fill`; `an_unknown_cabinet`; `twelve_shelves`.
- `shelfLabels.test.tsx`: `a_cabinet_label_while_filling_is_refused`.

## Acceptance criteria
- `cd apps/mobile && npx vitest run src/modules/scan && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
