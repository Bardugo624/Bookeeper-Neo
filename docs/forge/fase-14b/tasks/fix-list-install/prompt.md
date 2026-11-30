Leggi prima `docs/forge/fase-14b/CONTRATTO.md` e `docs/forge/fase-14/CONTRATTO.md` (§13). Guarda `docs/superpowers/specs/2026-11-30-bookeeper-admin/01-…`, `05-installazione.png`, `06-primo-invito.png` e `07-fatto.png`.

# Admin: i P3 dell'elenco e della procedura guidata

## Cosa fare

1. **`src/list/format.ts:33`:** con 0 minuti, «Controllato ora» / «Checked just now». Oggi dice «Controllato questo minuto».
2. **`src/list/summary.ts:15`:** il riassunto conta gli avvisi e gli aggiornamenti anche da uno stato più vecchio di 15 minuti, mentre la scheda dice «Controllo…». Uno stato vecchio non conta, come nella scheda.
3. **`src/list/ServerCard.tsx:90`:** se `installAbandon` fallisce, l'errore viene rilanciato dentro `void abandon()`. L'errore si mostra sulla scheda (`admin.errors.<code>`) e non si rilancia.
4. **`src/install/DoneStep.tsx:58`:** il promemoria «Il primo invito non è ancora stato usato» dipende solo dall'account di Admin. Deve guardare se la libreria c'è, e lo fa con `ownerInvite(id, false)`:
   - un rifiuto `setup_closed` vuol dire che la libreria esiste: il promemoria non compare;
   - una risposta vuol dire che l'invito aspetta ancora.
   - Non usare `facts.people`: il nucleo lo riempie solo quando Admin ha un account. Non serve toccare il nucleo.
   - **Quando:** appena «Fatto» si apre, se Admin non ha un account per il server, `DoneStep` chiama `ownerInvite(id, false)` una volta, senza aspettare un clic. Il promemoria compare solo se la chiamata risponde con l'invito. Mentre la risposta arriva, il promemoria non c'è. Con `setup_closed` non compare mai.
   - Chiedere l'invito qui va bene: se il container è ripartito, il nucleo ne prepara uno nuovo, ed è quello che il promemoria mostrerà.
   - Con `setup_closed` dentro il dialogo di «Mostra l'invito», il dialogo dice che la libreria è già stata creata, invece di chiudersi da solo.
5. **L'installazione** passa a `StepList` il fatto di ogni passo, come `05`: «/opt/bookeeper» (o la cartella in casa) per `prepare`, «31 di 41 MB» per `download`. Lo stesso vale nella scheda del server che lavora, dove serve.
6. **Le icone del primo invito** (`06`): «Invia per email» ha l'icona `mail`, e la nota «Il proprietario sei tu?» ha `user-plus`. Oggi c'è l'icona di condivisione e quella dell'utente. Il kit non le ha: aggiungi `mail` (`Mail` di Lucide) e `userPlus` (`UserPlus`) alla mappa di `packages/ui/src/base/Icon.tsx`, con il tratto delle altre, e al suo test se elenca i nomi.

## Test

- `src/list/format.test.ts`: «ora».
- `src/list/summary.test.ts`: `stale_statuses_are_not_counted`.
- `src/list/ServerCard.test.tsx`: `a_failed_abandon_shows_the_error`.
- `src/install/InstallWizard.test.tsx` (o il test di `DoneStep`):
  - `the_reminder_hides_once_the_invite_is_used`;
  - `install_steps_show_their_facts`.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm test -w @bookeeper/i18n` passano.
