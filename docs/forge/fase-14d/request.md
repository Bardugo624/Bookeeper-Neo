# Richiesta (fatta a mano, nella 2.7.0)

I P3 rimasti dopo la 14C, per la build di correzioni dopo la 2.6.1.

## Dalla 14C (Forge)
- `crates/bookeeper-admin-core/src/redact.rs:66` — la virgoletta di chiusura si cerca anche oltre la fine della riga: un valore di `Authorization` fra virgolette, senza chiusura, nasconde le righe di log seguenti fino alla virgoletta dopo. Il ripiego «nascondi il resto della riga» vale solo se non segue nessuna virgoletta.
- `apps/admin/src/bridge/hooks.tsx:175` — se l'operazione B finisce prima che arrivi una riga tardiva di A, quella riga cancella i passi e lo stato di B: il pannello mostra una finta operazione A con la sola riga tardiva.
- `.impeccable/design.json:244` — il file a fianco di `DESIGN.md` è aggiornato a metà: in `motion` manca `--bk-dur-breath`, `admin-dot-breathe` (riga 287) dice ancora «2.4s», in `typographyMeta` (riga 203) manca il monospazio.
- `apps/admin/src/install/install.module.css:456` — nel passo dell'invito i 8 px bianchi attorno al QR sono spariti: resta solo il margine del QR, circa 7 px. Il contratto chiedeva solo di non usare `--bk-on-primary`.
- `apps/desktop/src/modules/books/FieldChoices.tsx:56` — gli autori si confrontano come testo unito da virgole: `['Eco', 'Umberto']` e la versione con un solo autore `'Eco,Umberto'` danno lo stesso testo, e quella versione prende la spunta.
- `packages/ui/src/book/SourceList.module.css:25` — `.box .retry:hover` ha la stessa specificità di `.ghost:hover:not(:disabled)` di `Button`: vince solo per l'ordine degli import.
- `apps/mobile/src/modules/scan/resultTouch.test.ts:6` — il test cerca nel sorgente `/<SourceList\s+touch\b/` invece di montare il componente: con `touch` dopo un'altra prop, o `touch={true}`, fallisce anche se il comportamento è giusto.

## Dalla prova del proprietario sulla VPS
- `apps/admin/src/install/InstallWizard.tsx:60` — la scelta «Uso il mio server web» fatta nei «Controlli» vive solo nella pagina: se chiudi e riprendi l'installazione, «Indirizzo» torna su «Con il mio dominio». Va salvata con il passo.

## Dal CI della 2.6.2 (difetto reale, non solo P3)
- `packages/reader/vendor/foliate-js/view.js:530` — `#searchBook` fa tutto un capitolo in un solo compito: crea il documento, cerca, calcola un CFI per ogni risultato. Poi `search()` aggiunge tutti i segni. Sul telefono con una CPU lenta, un capitolo con molti risultati blocca la pagina fino a 238 ms (e2e del lettore, Chromium 390x844, «lento»: p95 262 ms contro un limite di 100 ms; prima 105 ms). Il ciclo in `packages/reader/src/frame/search.ts` divide solo il lavoro dopo. Serve lo stesso respiro a fette di 8 ms dentro il capitolo, con un test che lo provi.
