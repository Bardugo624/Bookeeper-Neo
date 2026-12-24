Leggi prima `docs/forge/fase-16/CONTRATTO.md` e `docs/superpowers/specs/2026-12-24-etichette-2/01-coda.png`.

# Computer: la coda, più chiara

## Cosa fare
In `apps/desktop/src/modules/labels/`:
- **Il nome del mobile accanto al codice**, per i libri e per gli spostati («~~7 · 2~~ → Corridoio 9 · 1»). Il nome si tronca per primo, il codice mai. Il filtro elenca «4 · Libreria grande».
- **Il gruppo «Senza posto»**, dopo «Spostati dopo la stampa» e prima di «Ripiani nuovi»: i libri mai stampati e non collocati. Parte non spuntato; gli altri gruppi, e i libri nuovi che vi arrivano, restano spuntati da soli. Uno spostato che oggi non ha posto resta fra gli «Spostati», spuntato. Nel modo «Scelti da Libri» il gruppo non c'è e tutto è spuntato.
- **Tutta la riga si tocca** per spuntarla. Per tastiera e lettori resta una casella sola per riga.
- **Le righe degli spostati** si leggono una volta: «era 7 · 2, ora 9 · 1, Corridoio».
- **Il fuoco** non finisce sotto la barra sospesa: margine di scorrimento in fondo alla lista (`scroll-margin-bottom` o `scroll-padding-bottom`; vedi `BookSheet.module.css`), pari all'altezza vera della barra, anche quando a 960×600 è più alta.
- **Il caricamento** mostra la forma della lista con lo `Skeleton` del kit, e resta annunciato.
- **La scheda del primo uso** conta anche le etichette dei ripiani: «312 libri e 6 ripiani · 5 fogli».
- **I testi** del server vecchio, come nella specifica.

## Test
- `useLabelsQueue`: `unplaced_books_have_their_own_group`; `a_moved_book_without_a_place_stays_in_moved`.
- `LabelsPage.test.tsx`: `unplaced_books_start_unticked`; `new_arrivals_start_ticked`; `the_whole_row_toggles` (un clic, un cambio solo, anche sulla casella); `rows_name_the_cabinet`; `a_moved_row_is_read_once`; `the_first_use_card_counts_the_shelves`.

## Acceptance criteria
- `cd apps/desktop && npx vitest run src/modules/labels src/kit && npm run typecheck` passa.
- `npm test -w @bookeeper/i18n` passa.
