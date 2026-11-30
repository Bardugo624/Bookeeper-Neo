Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§2, §13), il brief `apps/admin/.impeccable/surfaces/src-main-tsx.md`, la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Chiavi delle fonti», «Dominio e HTTPS»), `DESIGN.md` e lo schizzo `11-chiavi.png`.

# Admin: chiavi delle fonti, dominio e HTTPS

## Cosa fare

### `KeysArea` (`11`)

Riempi lo stub `src/server/areas/keys/KeysArea.tsx`.

- **`PageTitle` «Chiavi delle fonti»:** sotto, «Le chiavi restano sul server. Qui vedi solo le ultime quattro lettere.»
- **Google Books, in un `Panel`** (`googleKeyInfo`):
  - **in alto:** il nome (15 px, 600), il `Tag` dello stato (attiva `acc`, non vale più `warn`, quota finita `warn`, non c'è neutro) e a destra «chiave …k3Qa»;
  - **sotto, una frase:**
    - non vale più: «Google risponde “chiave non valida”. Le ricerche usano le altre fonti, ma trovano meno copertine.»;
    - quota finita: «Le ricerche usano le altre fonti. La quota torna domani.»;
    - attiva: «Google Books risponde.»;
    - non c'è: «Senza chiave, Bookeeper usa le altre fonti.»;
  - **«Nuova chiave»:** un campo in monospazio e «Prova e salva» (`primary`) → `googleKeySave(id, key, false)`:
    - `ok`: «Provata e salvata.»;
    - `quota`: «Salvata. Google ha finito la quota di oggi: la chiave è giusta.»;
    - `invalid_key`: «Google dice che non vale: non l'ho salvata.» (in `--bk-warn-strong`);
    - `unreachable`: «Google non risponde. La salvo lo stesso?» con «Salva lo stesso» → `force: true`;
  - **sotto il campo:** «La provo con una ricerca vera prima di salvarla.» e «Come si ottiene una chiave» (`openExternal` su `https://developers.google.com/books/docs/v1/using#APIKey`);
  - **«Togli la chiave»** (`ghost`): un dialogo normale, non rosso, perché si rimette in un attimo → `googleKeyRemove`;
  - **`editable: false`:** al posto del campo, la spiegazione: «Questo server legge la chiave da un'altra parte: la cambi dove l'hai messa.»
- **«Fonti senza chiave»:** con un account (`sourceStats`), una riga per fonte: SBN, Open Library, Library of Congress, DNB, BnF e BNE. Ognuna ha lo stato («risponde · 1,2 s», «in pausa fino alle 14:30»). Senza account: l'elenco senza stati.

### `DomainArea`

Riempi lo stub `src/server/areas/domain/DomainArea.tsx`. Il contenuto viene da `tlsInfo`, secondo `managedBy`.

- **`admin`** (Caddy di Admin):
  - il dominio;
  - il certificato: chi l'ha dato, «valido fino al …», l'impronta in monospazio;
  - un riquadro ambra con `lastRenewalError`, se c'è, e «Riprova il rinnovo» → `caddyRestart`, con `StepList`;
  - «Cambia dominio»: un `Dialog` con il campo, il controllo DNS (`checkDomain`) e l'email → `domainChange`;
  - l'email degli avvisi.
- **`external`:**
  - in cima «Il server web non lo gestisco io»;
  - l'indirizzo pubblico e il certificato visto da fuori;
  - le righe di esempio per Caddy e nginx in `TechDetails`.
- **`server`** (casa, HTTPS del server): l'impronta e la frase di verifica, grande, e la nota «Le app mostrano la stessa frase al primo collegamento: se è uguale, il server è il tuo.»

**Copia** in `akeys.json`. **Scenari:**
- `keys` (11): Google non vale più, con le statistiche;
- `domain`: Caddy con l'errore di rinnovo.

## Test

- `src/server/areas/keys/KeysArea.test.tsx`:
  - `shows_the_status_and_last_four`;
  - `ok_saves`;
  - `invalid_is_not_saved`;
  - `quota_is_saved_with_the_note`;
  - `unreachable_asks_to_force`;
  - `remove_asks_a_plain_confirmation`;
  - `not_editable_explains`;
  - `stats_need_an_account`.
- `src/server/areas/domain/DomainArea.test.tsx`:
  - `admin_caddy_offers_retry_and_change`;
  - `change_domain_checks_dns_first`;
  - `external_is_read_only`;
  - `home_shows_the_phrase`.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa.
- Lo scenario `keys` somiglia a `11` a 1120×720.
