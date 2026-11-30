Leggi prima `docs/forge/fase-14b/CONTRATTO.md` e `docs/forge/fase-14/CONTRATTO.md` (§13). Guarda `docs/superpowers/specs/2026-11-30-bookeeper-admin/10-persone.png`, `11-chiavi.png` e `12-accesso.png`.

# Admin: persone, accesso e chiavi, i loro P3

## Cosa fare

1. **I tempi relativi** in `PeopleArea` (e in `apeople.json`) usano `Intl.RelativeTimeFormat` con `numeric: 'auto'`: «ieri», non «1 giorno fa».
2. **`src/server/areas/access/AccessArea.tsx:85`:** una frase sbagliata della chiave non si vede nel dialogo della frase: l'errore `ssh_key_passphrase` va nella pagina, dietro il dialogo aperto. L'errore si mostra dentro il dialogo, sotto il campo.
3. **`src/server/areas/keys/KeysArea.tsx`, la lista delle fonti** (`11`):
   - SBN e Open Library hanno ognuna la sua riga con il tempo;
   - le altre (Library of Congress, DNB, BnF, BNE) stanno in una riga sola, «rispondono», quando rispondono tutte;
   - una fonte in pausa o che fallisce ha la sua riga ambra;
   - la pagina sta in 720 px.
4. **`KeysArea.tsx:82`:** dopo «Salva lo stesso», la pagina dice «Provata e salvata.» anche se la chiave non è stata provata. Con `unreachable` e `saved: true`: «Salvata senza prova: Google non rispondeva.»
5. **`KeysArea.tsx:101`:** se togliere la chiave fallisce, il messaggio è quello del salvataggio. Serve un messaggio suo: «Non sono riuscito a togliere la chiave.»
6. **`KeysArea.tsx:186`:** dopo «Google non risponde. La salvo lo stesso?», cambiare il campo deve togliere la domanda. Altrimenti «Salva lo stesso» salva una chiave mai provata.
7. **`akeys.json:11`:** “chiave non valida” diventa «chiave non valida» in italiano. L'inglese tiene “ ”.

## Test

- `src/server/areas/people/PeopleArea.test.tsx`: `yesterday_reads_ieri`.
- `src/server/areas/access/AccessArea.test.tsx`: `a_wrong_passphrase_shows_in_the_dialog`.
- `src/server/areas/keys/KeysArea.test.tsx`:
  - `responding_sources_are_grouped`;
  - `a_paused_source_has_its_own_row`;
  - `a_forced_save_says_it_was_not_tested`;
  - `a_failed_remove_has_its_own_message`;
  - `editing_the_key_clears_the_force_question`.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm test -w @bookeeper/i18n` passano.
- Lo scenario `keys` sta in 720 px, come `11`.
