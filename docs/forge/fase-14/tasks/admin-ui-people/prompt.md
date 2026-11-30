Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§2, §13), il brief `apps/admin/.impeccable/surfaces/src-main-tsx.md`, la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Persone e inviti», «Accesso»), `DESIGN.md` («Zona pericolosa») e gli schizzi `10-persone.png` e `12-accesso.png`. Le regole dei ruoli del server sono in `crates/bookeeper-core/src/api/users.rs` (`may()`). La finestra d'invito dell'app per computer è un buon esempio: `apps/desktop/src/modules/people/InviteDialog.tsx`.

# Admin: persone e inviti, accesso e account

## Cosa fare

### `PeopleArea` (`10`)

Riempi lo stub `src/server/areas/people/PeopleArea.tsx`.

- **Senza account** (`server.account === null`):
  - **il primo invito:** `ownerInvite(id, false)`. Se risponde (la libreria non c'è ancora), una scheda col `QrCode`, il `CopyField` del link, «Invia per email» e «Fanne uno nuovo» (`ownerInvite(id, true)`). Con `setup_closed` la scheda non c'è.
  - **«Per vedere le persone entra con il tuo account»,** con due strade (`PillTabs`):
    - «Accedi»: email e password → `apiLibraries`; con più librerie si sceglie quale; poi `apiLogin`;
    - «Usa un codice di collegamento»: il codice creato nell'app, in Impostazioni › Dispositivi → `apiPair`.
  - Gli errori `api_auth`, `rate_limited` e `api_unreachable` si dicono sotto il modulo.
- **Con un account:**
  - **`PageTitle` «Persone e inviti»:** sotto, «4 persone · un invito in attesa»; a destra «Invita qualcuno» (`primary`, con l'icona).
  - **«Inviti in attesa»** (`SectionTitle`, solo se ce ne sono): righe con l'icona della busta, «Invito come {ruolo}», «creato da {nome} · scade fra {n} giorni», e «Ritira» → conferma rossa → `inviteRevoke`.
  - **«Persone»:** righe con:
    - le iniziali in un cerchio `--bk-accent-surface-strong`;
    - il nome;
    - sotto, «Tu · email», l'email, oppure «N dispositivi»;
    - il ruolo (`Tag`, `acc` per il proprietario), l'ultima volta e il `Menu`.
  - **Il menu** ha «Cambia ruolo» (Admin, Membro, Ospite), «Rendi proprietario» (conferma rossa: «passi la libreria a {nome}») e «Togli dalla libreria» (conferma rossa).
  - **Le voci seguono le regole di `may()`:** il proprietario gestisce tutti tranne sé; un admin gestisce membri e ospiti; un membro non vede il menu. Il server decide comunque, e un `api_forbidden` si dice.
  - **In fondo:** «Entri come {nome}, {ruolo}. Bookeeper Admin è uno dei suoi dispositivi.»
- **«Invita qualcuno»:** un `Dialog`.
  - Il ruolo: Admin solo se entri come proprietario, poi Membro e Ospite; di serie Membro.
  - La durata: da 1 a 30 giorni, 7 di serie.
  - «Crea l'invito» → `inviteCreate`. Poi, nello stesso dialogo, il `QrCode`, il `CopyField` del link, il codice e «Il link si vede solo adesso».
- **`api_session_expired`** riporta alla richiesta di accesso, con la frase.

### `AccessArea` (`12`)

Riempi lo stub `src/server/areas/access/AccessArea.tsx`.

- **`PageTitle` «Accesso»,** «Come Bookeeper Admin entra nella VPS» (in casa: «Come Bookeeper Admin entra nel server»).
- **Chiave rifiutata** (`accessInfo.refused`): il riquadro in cima, con il lucchetto su `--bk-warn-bg`, il titolo e la frase della specifica. Le azioni:
  - «Entra con la password e rimetti la chiave»: un `Dialog` con la password → `sshReinstallKey`;
  - «Usa un'altra chiave»: `pickKeyFile`, la frase se serve → `sshUseKeyFile`.
- **«Collegamento»** (solo VPS): l'indirizzo («root@203.0.113.24 · porta 22»), la chiave di questo computer e l'impronta della VPS in monospazio, con la data. Poi «Cambia chiave» → `sshRotateKey`, con `StepList` e `TechDetails`.
- **«Account»:** «Entri come {nome} ({ruolo})» con «Esci» → `apiLogout` (un dialogo normale), oppure «Accedi» → `/server/:id/people`.

**Copia** in `apeople.json`. **Scenari:**
- `people` (10): con account da proprietario, un invito e quattro persone;
- `signin`: senza account, con il primo invito già usato;
- `access` (12): la chiave rifiutata.

## Test

- `src/server/areas/people/PeopleArea.test.tsx`:
  - `without_account_asks_to_sign_in`;
  - `login_with_two_libraries_asks_which`;
  - `pairing_code_signs_in`;
  - `owner_invite_card_shows_only_before_setup`;
  - `invite_dialog_offers_admin_only_to_the_owner`;
  - `a_created_invite_shows_link_qr_and_code_once`;
  - `revoke_asks_a_red_confirmation`;
  - `the_menu_follows_the_role_rules`;
  - `make_owner_asks_a_red_confirmation`;
  - `session_expired_goes_back_to_sign_in`.
- `src/server/areas/access/AccessArea.test.tsx`:
  - `refused_key_offers_password_and_key_file`;
  - `rotate_key_shows_the_steps`;
  - `logout_and_sign_in`;
  - `at_home_there_is_no_ssh_block`.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa.
- Gli scenari `people` e `access` somigliano a `10` e `12` a 1120×720.
