Leggi prima `docs/forge/fase-16/CONTRATTO.md` e lo stato `05-ristampa.png`.

# Computer: «Ristampa un mobile»

## Cosa fare
- **`ReprintDialog.tsx`** in `modules/labels/`, dal bottone in alto a destra nella pagina: il mobile (`Select`, «4 · Libreria grande»), i ripiani («Tutti», oppure uno o più), che cosa (i libri, i ripiani, il mobile) coi numeri, il totale coi fogli del formato in uso.
  - I numeri seguono i ripiani scelti. Vengono da `POST /labels/entries`; mentre arrivano, il totale non mostra quelli di prima come fossero giusti.
  - «Continua» è spento quando non c'è niente da stampare, e si capisce perché.
  - Una libreria senza mobili: il bottone nella pagina non c'è.
- **`?shelf=`** nella pagina, col gancio di `lab2-history`: «Libreria grande · 148», «Libreria grande, ripiani 1 e 2 · 48».
- **Più di 2000 etichette:** il dialogo lo dice e chiede di scegliere meno ripiani, prima di andare avanti.
- **Da Scaffali:** nel pannello del mobile (`ShelfPanel.tsx`) un bottone «Etichette» che porta a `/labels?reprint={id}`, solo per chi può modificare. Chiudere il dialogo toglie `reprint` dall'indirizzo.
- **Le etichette dei mobili** nelle righe della lista: «Libreria grande», «etichetta del mobile», il numero.

## Test
- `ReprintDialog.test.tsx`: `everything_but_the_cabinet_is_ticked`; `counts_follow_the_chosen_shelves`; `continue_opens_those_labels`; `nothing_to_print`; `too_many`.
- `LabelsPage.test.tsx`: `a_cabinet_can_be_reprinted_in_shelf_order`; `the_dialog_opens_from_the_address`.
- `ShelvesPage.test.tsx`: il bottone c'è per chi modifica e non per gli ospiti.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/modules/shelves src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
