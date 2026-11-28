Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Telefono: leggere le etichette nella scansione

## File
- `apps/mobile/src/platform/scanner.ts`, `types.ts` e `platform.test.ts`.
- In `apps/mobile/src/modules/scan/`: `isbn.ts` e `isbn.test.ts`, `ScanPage.tsx`, `useScanFlow.ts`, il nuovo `RowSheet.tsx` e il nuovo `labelScan.test.tsx`.
- I testi in `mscan.json` (it ed en).

## Cosa fare
- I formati della sezione «Telefono» del contratto: `data_matrix` con BarcodeDetector e con zxing.
- `classifyCode` riconosce i codici di etichetta (`{ kind: 'label', code }`), prima degli altri casi.
- In `/scan`, un codice di etichetta si risolve con `resolveLabel`:
  - un libro apre `/books/{id}`;
  - un ripiano apre `RowSheet`, un foglio dal basso come `ResultSheet`, che segue lo schizzo `08-telefono.png` (a sinistra):
    - «Ripiano», la collocazione grande in Inter 700 tabellare, «{mobile}, ripiano {n}» in Lora, «{stanza} · N libri»;
    - «Riempi questo ripiano», nascosto agli ospiti, porta a `/scan/shelf?shelf=…&row=…`;
    - «Vedi i libri» porta a `/shelves/{id}`.
  - Un 404 dà «Nessun libro con il numero N» oppure «Questo ripiano non c'è più».
  - Senza rete, «Serve la rete per leggere le etichette.»
- Mentre `RowSheet` è aperto la fotocamera si ferma, come per `ResultSheet`.

## Test
- `platform.test.ts`: la lista dei formati con `data_matrix`.
- `isbn.test.ts`: `label_codes_are_recognised`, con `BK:412` e `SH:12.3`; `BK:0` e `SH:1.13` restano rumore.
- `labelScan.test.tsx`, con il client finto:
  - `book_label_opens_the_book`;
  - `row_label_opens_the_row_sheet`;
  - `guests_do_not_see_fill_this_shelf`;
  - `unknown_label_says_so`;
  - `offline_label_says_a_connection_is_needed`.

## Acceptance criteria
- `npm test -w @bookeeper/mobile -- src/modules/scan src/platform` e `npm test -w @bookeeper/i18n` passano.
- `npm run typecheck -w @bookeeper/mobile` passa.
