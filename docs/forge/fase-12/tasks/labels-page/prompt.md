Leggi prima `docs/forge/fase-12/CONTRATTO.md`.

# Computer: la pagina Etichette con la coda

## File
In `apps/desktop/src/modules/labels/`: `routes.tsx`, `LabelsPage.tsx` e `.module.css`, `QueueList.tsx` e `.module.css`, `FirstUse.tsx`, `useLabelsQueue.ts`, `labelsPage.test.tsx`. I testi in `packages/i18n/src/locales/{it,en}/labels.json`.

I file vecchi del modulo (`LabelsDialog`, `SheetPreview`, `labelsModel`, `useLabelsPdf`, `index.ts`) non si toccano: se ne occupa `labels-entry`.

## Cosa fare
- `routes.tsx` è il modulo della sezione «Computer» del contratto:
  - `useLabelsCount` legge `labelsCount().total` e si aggiorna come `useOverdueCount`;
  - `useCanWriteLabels` usa `usePermission().can('write')`.
- `LabelsPage` segue gli schizzi `01-coda.png`, `05-primo-uso.png` e `06-vuota.png` e la specifica (sezioni «La coda», «Primo uso», «Coda vuota» e «Libri scelti a mano»).
  - L'intestazione usa `PageHeader`.
  - Il filtro «Mobile» è un `Select` del kit.
  - I tre gruppi hanno l'intestazione in maiuscoletto, la casella a tre stati, il numero e il suggerimento a destra.
  - Le righe sono alte 46 px; per gli spostati la collocazione vecchia è barrata e c'è la freccia `arrowRight` in `--bk-warn`.
  - «Altri N» apre il gruppo.
- La selezione:
  - all'apertura tutto è spuntato;
  - ogni riga e ogni gruppo si spunta e si toglie;
  - la selezione vive nella pagina.
- Il modo «Scelti da Libri» (`?books=`):
  - usa `labelsBooks`;
  - mostra in cima «Scelti da Libri · N», con ✕ per tornare alla coda;
  - ha un gruppo solo, nell'ordine della richiesta.
- Il primo uso compare quando `last_printed_at` è `null` e la coda non è vuota.
  - Mostra fino a tre mobili e «Altri N mobili»; scegliere un mobile lo mette nel filtro.
  - Nella coda filtrata per mobile l'etichetta di ogni ripiano viene prima dei suoi libri.
- Lo spazio della barra del foglio, in fondo, resta vuoto: la barra arriva con `labels-sheet-bar`.
  - Esporta da `LabelsPage` la selezione ordinata, come lista di elementi `{ book } | { row }`, e il filtro, così la barra li può usare.
- Il 404 del server vecchio dà il messaggio della specifica.
- Gli errori di rete usano `ErrorState` del kit dell'app.
- Le caselle:
  - hanno l'aspetto di `modules/books/SelectionCheckbox.tsx`, con `indeterminate` per i gruppi;
  - il nome accessibile è «Seleziona {titolo}».
- I testi italiani e inglesi sono quelli della specifica. Per «mobile» e «ripiano» in inglese usa i termini di `shelves.json`.

## Test
- `labelsPage.test.tsx`, con il client finto:
  - `groups_the_queue_in_three_sections_in_shelf_order`;
  - `moved_rows_show_the_old_place_struck_through`;
  - `everything_starts_selected_and_groups_are_tristate`;
  - `filtering_by_unit_keeps_only_its_rows`;
  - `first_use_offers_the_units`;
  - `empty_queue_says_everything_is_up_to_date`;
  - `books_from_the_library_view_replace_the_queue`;
  - `old_server_shows_the_update_message`;
  - `nav_item_hidden_for_guests`;
  - `badge_counts_the_queue`.

## Acceptance criteria
- `npm test -w @bookeeper/desktop -- src/modules/labels` passa.
- `npm test -w @bookeeper/i18n` passa.
- `npm run typecheck -w @bookeeper/desktop` passa.
- La pagina rispetta il contratto della direzione (`apps/desktop/.impeccable/surfaces/src-modules-labels-labelspage-tsx.md`): FIRST VIEWPORT e i token del kit, nessun colore nuovo.
