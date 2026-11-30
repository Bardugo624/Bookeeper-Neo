Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§2, §13), il brief `apps/admin/.impeccable/surfaces/src-main-tsx.md`, la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Aggiungere un server», «Collegare un server che c'è già»), `DESIGN.md` e gli schizzi `03-controlli.png`, `04-indirizzo.png`, `05-installazione.png`, `06-primo-invito.png`, `07-fatto.png`.

# Admin: aggiungere un server e collegarne uno che c'è già

## Cosa fare

### `src/install/InstallWizard.tsx`

Riempi lo stub: `/add` (nuovo; `?place=local|vps` sceglie già la strada) e `/add/:id` (ripresa).
- **La vista:**
  - sotto la barra del titolo, un filetto;
  - a sinistra la colonna dei passi (232 px): «Nuovo server», sotto «Su questo computer» o «Su una VPS · <indirizzo>», poi la lista ordinata dei passi con `aria-current="step"`;
  - a destra il pannello del passo (padding 28/36 px): titolo Lora 24, la frase sotto, il contenuto, il piede con «Indietro» (`ghost`) a sinistra e l'azione principale a destra.
- **I passi** vengono dal record (`install.step`, `install.done`). In casa: Dove, Controlli, Indirizzo, Installazione, Il primo invito, Fonti, Fatto. Sulla VPS c'è anche Accesso, dopo Dove.
- **Dove:**
  - le due scelte, come le schede di `02-primo-avvio.png`, scritte qui: `list/FirstRun` è di un altro compito, non importarla;
  - «Su questo computer» è spenta, con la ragione, se un server locale c'è già;
  - il nome nell'elenco («Casa», «La mia VPS»);
  - per la VPS: indirizzo, porta (22), utente (root);
  - «Continua» chiama `installStart`, poi `/add/:id`.
- **Accesso:**
  - le tre strade della specifica come scelte a scheda («Con la password», già scelta);
  - per la chiave di questo computer: la riga pubblica (`sshPublicKey`) in un `CopyField` e «Ho messo la chiave, prova»;
  - per il file: `pickKeyFile` e la frase.
  - `vpsConnect`; con `{ state: 'hostKey' }`, un riquadro con l'impronta in monospazio, «Se il fornitore te la mostra, confrontala.», e «Sì, è lei» (`vpsTrustHostKey`, poi di nuovo `vpsConnect`).
  - Gli errori (`ssh_auth_refused`, `ssh_unreachable`, `not_root`, …) si dicono con `admin.errors.<code>`.
- **Controlli** (`03`):
  - le righe di `installChecks` in un `Panel`, ognuna con l'icona (spunta `--bk-ok-strong`, avviso `--bk-warn-strong`), il nome e a destra il valore;
  - sotto, il riquadro ambra del problema più importante con le sue azioni:
    - `downloadDocker`: «Scarica Docker Desktop» con `openExternal` su `https://www.docker.com/products/docker-desktop/`, poi «Ho installato Docker, ricontrolla»;
      - la frase: «Serve Docker Desktop. È gratuito per uso personale, per lo studio e per le organizzazioni piccole. Lo installi tu, con il suo programma: io non installo niente senza chiedere. Poi torna qui, riprendo da questo punto.»;
      - nei «Dettagli tecnici»: «Va bene anche un altro motore compatibile con `docker compose`, come Rancher Desktop.»;
      - su Linux il link porta a `https://docs.docker.com/engine/install/`;
    - `installDocker`: «Installa Docker» → `installDocker`, con `StepList` e `TechDetails` dagli eventi;
    - `useExternal`: passa a Indirizzo con la scelta «Ho già un server web»;
    - `changePort`: propone `params.suggested`;
    - `adopt`: «Collegalo» → `/connect/:id`.
  - «Dettagli tecnici» chiuso;
  - nel piede, «Puoi chiudere: la prossima volta riparto da qui.»;
  - «Continua» solo quando non ci sono problemi bloccanti.
- **Indirizzo** (`04`):
  - sulla VPS, le due scelte a scheda. «Con il mio dominio» ha il `Tag` «Consigliato», il campo del dominio con `checkDomain` mentre si scrive (dopo 500 ms ferma), la risposta sotto (spunta verde o avviso ambra), e l'email facoltativa;
  - «Ho già un server web» ha l'indirizzo pubblico e le righe di esempio per Caddy e nginx in `TechDetails`;
  - in casa, gli indirizzi di `localAddresses` (scelta se sono più di uno) e la porta;
  - «Continua» → `installSetAddress`.
- **Installazione** (`05`): parte da sola (`installRun`).
  - Una `StepList` con le frasi della specifica: «Scarico Bookeeper Server {version} dal sito di Bookeeper» con «31 di 41 MB» e la `FillBar`; «Aspetto il certificato per {domain}».
  - «Dettagli tecnici» aperto, dalle `TechLine`.
  - Un errore mostra la frase, «Riprova» (`installRun` di nuovo) e i passi fatti.
- **Il primo invito** (`06`):
  - `ownerInvite(id, false)`;
  - il `Panel` con il `QrCode` (132 px, fondo bianco anche nel tema scuro) e, a destra, «Invito del proprietario», il `CopyField` del link, la nota e «Invia per email»;
  - «Invia per email» apre `mailto:` con oggetto e testo da `ainstall.json`, senza destinatario, con `openExternal`;
  - sotto, la nota `--bk-accent-surface` «Il proprietario sei tu?» con «Crea l'account qui»: un `Dialog` col modulo (nome della libreria, il tuo nome, email, password e «Ripeti la password», con i limiti di `apps/desktop/src/modules/welcome/validate.ts`) → `createOwner`;
  - poi «Lo ritrovi in Persone e inviti finché nessuno lo usa.» e «Continua».
- **Fonti:** il campo «Chiave di Google Books (facoltativa)», «Prova e salva» (`googleKeySave(id, key, false)`), «Salta», e «Come si ottiene una chiave» (`openExternal` sulla guida di Google: `https://developers.google.com/books/docs/v1/using#APIKey`).
  - Con `unreachable` chiede «Salvo lo stesso?»;
  - con `invalid_key` dice che non l'ha salvata.
- **Fatto** (`07`):
  - il cerchio con la spunta su `--bk-ok-bg`;
  - «Il server è pronto», con la versione e l'HTTPS, o la frase di verifica in casa (da `tlsInfo`);
  - «Per le app» con il `CopyField` dell'indirizzo;
  - il promemoria del primo invito, se non è stato usato;
  - «Vai al server» (`installFinish`, poi `/server/:id/overview`) e «Tutti i server».
- **Ogni passo finito** fa avanzare il record dal lato nativo. La pagina legge il record a ogni ritorno.

### `src/install/ConnectWizard.tsx`

Riempi lo stub: `/connect` e `/connect/:id`.
- Passi: Dove (questo computer o VPS), Accesso (come sopra), «Ho trovato» (`adoptScan`), Fatto.
- «Ho trovato» mostra la frase della specifica, «Ho trovato Bookeeper 2.5.0 in /opt/bookeeper…», con i fatti in una `<dl>`, e «Collega» (`adoptConfirm`).
- Senza risultato: «Qui non c'è un Bookeeper», con «Installalo» → `/add/:id`.
- Alla fine, l'invito ad accedere per persone e inviti → `/server/:id/people`.

**Copia** in `ainstall.json`. **Scenari:** `checks`, `address`, `installing` (con `live` al passo `download` al 76%), `owner-invite`, `done`, `adopt`, come gli schizzi.

## Test

- `src/install/InstallWizard.test.tsx`:
  - `a_new_local_server_goes_through_the_steps` (mock con `scripts`);
  - `a_vps_asks_for_the_host_key_then_continues`;
  - `docker_missing_offers_the_download`;
  - `busy_ports_switch_to_the_external_choice`;
  - `the_domain_is_checked_while_typing`;
  - `a_failed_install_offers_retry_and_keeps_done_steps`;
  - `the_owner_invite_shows_qr_link_and_email`;
  - `create_owner_validates_and_calls_the_bridge`;
  - `an_invalid_google_key_is_not_saved`;
  - `resuming_opens_the_saved_step`.
- `src/install/ConnectWizard.test.tsx`:
  - `a_found_server_is_connected`;
  - `nothing_found_offers_install`.
- `src/install/steps.test.ts`: i passi giusti in casa e sulla VPS.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa.
- Gli scenari `checks`, `address`, `installing`, `owner-invite` e `done` somigliano a `03`–`07` a 1120×720, nei due temi.
