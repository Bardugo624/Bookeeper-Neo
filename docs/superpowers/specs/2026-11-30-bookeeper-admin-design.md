# Bookeeper Admin (fase 14) — design

Data: 2026-11-30. Stato: brief approvato dal proprietario, con tre aggiunte («Confermo con in unica aggiunta…»). Il piano di lavoro è in `docs/forge/fase-14/`.

Bookeeper Admin è una nuova app per computer. Installa i server Bookeeper e li tiene in ordine: su questo computer con Docker, o su una VPS con SSH e l'API del server.

- Gli stati disegnati sono in `docs/superpowers/specs/2026-11-30-bookeeper-admin/`. Gli HTML usano `kit.css`, con i valori dei token.
- Il brief della superficie, con il contratto della direzione, è in `apps/admin/.impeccable/surfaces/src-main-tsx.md`.
- Lo schizzo delle tre strutture è in `apps/desktop/.impeccable/mocks/decision/admin.png` (fuori da git).

## Decisioni del proprietario

- **Per chi:** «Tutti e due». Chi non è esperto legge frasi semplici. Chi lo è apre «Dettagli tecnici» e vede i comandi e il loro esito.
- **Accesso alla VPS:** SSH e l'API del server.
- **Prima versione:**
  - installazione guidata;
  - stato e diagnosi;
  - aggiornamenti;
  - chiavi delle fonti, dominio e HTTPS, accesso alla macchina.
- **Aggiunte alla conferma:**
  - persone e inviti fanno parte della prima versione, compreso il primo invito, quello del proprietario, creato col server;
  - Caddy è la scelta di serie per l'HTTPS, e se ne può fare a meno;
  - l'immagine del server arriva dal nostro sito, `updates.neokeeper.dev`.
- **Server in casa:** Docker ovunque.
- **Server:** più di uno.
- **Struttura:** «B · I tuoi server», scelta fra tre schizzi: il registro del server, i tuoi server, stato e dettagli.
- **Nome:** Bookeeper Admin.

## Obiettivi

1. Da zero a un server acceso senza scrivere un comando, in casa o su una VPS.
2. Dall'elenco si capisce in cinque secondi come sta ogni server.
3. Aggiornare è un tasto. Prima c'è una copia del database, dopo un controllo. Se il server nuovo non risponde, Admin torna da solo alla versione di prima.
4. Il primo invito nasce col server. Poi persone e inviti si gestiscono da qui.
5. Le chiavi (Google Books, accesso SSH) stanno nel portachiavi del sistema e si cambiano da qui. Da qui si controllano anche dominio e HTTPS.
6. Bookeeper Admin si aggiorna da solo, come l'app.

## Non obiettivi

- Copie di sicurezza e ripristino della libreria. Resta solo la copia del database fatta prima di ogni aggiornamento.
- I dispositivi delle persone.
- Chiavi di archivi esterni.
- Una versione per telefono.
- Installare Docker sul computer di casa: Admin lo controlla e spiega come fare, non lo installa.
- Server raggiungibili solo con l'API, senza SSH.
- L'HTTPS pubblico per il server di casa, con dominio e porte aperte sul router.
- Un installer col marchio per Admin: usa quelli standard di Tauri.
- La condivisione in casa dell'app per computer: resta nelle Impostazioni dell'app.
- Modificare un server web che c'era già sulla VPS, come Caddy di sistema o nginx.

## Cosa sarebbe un fallimento anche se funziona

- **Una scheda verde che mente:** il server non risponde e lo stato è vecchio, senza dirlo.
- **Un aggiornamento che rovina:** lascia il server spento, o torna indietro perdendo dati.
- **Un segreto in chiaro:** in un file di Admin, nel suo log, nei «Dettagli tecnici», in un errore o su una riga di comando della VPS.
- **Admin che tocca altro sulla VPS:** container, file, server web o utenti che non sono di Bookeeper.
- **Un'immagine non controllata:** installata senza firma valida o con un'impronta diversa da quella del manifest.
- **Un'impronta cambiata accettata in silenzio:** quella della VPS o quella del certificato di casa.
- **Una procedura guidata che non si riprende** dopo una chiusura o un errore.
- **Docker installato in casa senza chiedere.**

## Come si usa

### I tuoi server (`01-i-tuoi-server.png`, `13-tanti-server.png`)

- **Disposizione:** una colonna di 960 px al massimo. In alto «I tuoi server» (Lora 28) e il riassunto.
- **Il riassunto:** «2 server · uno ha un aggiornamento», «5 server · due chiedono attenzione · uno si sta aggiornando».
- **Le schede:** una griglia di schede larghe almeno 300 px, in ordine alfabetico. L'ordine non cambia con lo stato: un server sta sempre al suo posto.
- **Una scheda contiene:**
  - il pallino;
  - il nome (Lora 18);
  - dove sta: «Questo computer», o il dominio (se manca, l'indirizzo della VPS);
  - la frase dello stato;
  - quattro fatti: Versione, Indirizzo (casa) o HTTPS (dominio), Disco, Chiavi;
  - in fondo l'azione che serve.
- **Il pallino:**
  - verde (`--bk-ok`): il server va;
  - ambra (`--bk-warn`): chiede attenzione;
  - `--bk-accent-control` con un alone: sta lavorando;
  - vuoto: non si sa ancora.
  - Il rosso non c'è: in quest'app compare solo nelle conferme, come vuole `DESIGN.md`.
- **La frase dello stato:** una sola, la prima vera di questo elenco:
  1. il lavoro in corso: «Installo Bookeeper», «Aggiorno alla 2.5.1», «Riavvio il server»; sotto, il passo e la `FillBar`;
  2. «Installazione a metà»;
  3. «La VPS non risponde», «Il server è fermo», «Docker non è acceso»;
  4. «La VPS ha rifiutato la chiave»;
  5. «Aggiornamento annullato: è tornato alla 2.5.0», per 24 ore;
  6. «Il certificato scade fra 6 giorni», quando restano meno di 14 giorni;
  7. «La chiave di Google Books non vale più»;
  8. «Restano 1,4 GB sul disco», sotto 2 GB liberi;
  9. «Google Books ha finito la quota di oggi»;
  10. «C'è la versione 2.5.1»: il pallino resta verde, perché non è un guasto;
  11. «Va tutto bene».
- **L'azione della scheda:** quella del primo problema: «Riprendi», «Riavvia il server», «Entra con la password», «Aggiorna alla 2.5.1», «Vedi perché». Se va tutto bene, al suo posto c'è «Controllato 2 minuti fa».
- **Aprire un server:** si tocca il nome, che è un link. Le azioni sono bottoni a parte, mai dentro il link.
- **Quando controlla:** all'apertura, ogni 5 minuti con la finestra aperta, e con «Ricontrolla».
  - Si vede subito l'ultimo stato salvato, con l'ora.
  - Un controllo più vecchio di 15 minuti mostra il pallino vuoto e «Controllo…», finché non arriva quello nuovo.
- **Tanti server:** la pagina scorre. Il riassunto conta i server che chiedono attenzione e quelli che lavorano.

### Primo avvio (`02-primo-avvio.png`)

- Senza server compare «Il tuo primo server», con due schede: «Su questo computer» e «Su una VPS».
- Sotto: «Hai già un server Bookeeper? Collegalo».
- **Su questo computer** si può avere un solo server. Se c'è già, la scelta è spenta e spiega perché.

### Aggiungere un server

È una vista intera, non un dialogo:
- a sinistra la colonna dei passi (232 px), con quelli fatti spuntati;
- a destra il pannello del passo.

**I passi:**
- in casa: Dove, Controlli, Indirizzo, Installazione, Il primo invito, Fonti, Fatto;
- su una VPS: Dove, Accesso, Controlli, Indirizzo, Installazione, Il primo invito, Fonti, Fatto.

**Si riprende:**
- ogni passo finito si salva;
- se si chiude, la scheda del server dice «Installazione a metà», con «Riprendi» e «Lascia perdere»;
- «Indietro» funziona fino all'Installazione, poi si va solo avanti.

**Dove.** Le due scelte del primo avvio, più il nome nell'elenco: «Casa» in casa, «La mia VPS» su una VPS. Per una VPS servono anche:
- l'indirizzo (IP o nome);
- la porta SSH (22);
- l'utente (root).

**Accesso (solo VPS).** «Come entro la prima volta?»
- **Con la password,** già scelto. La password serve una volta, per mettere sulla VPS la chiave di questo computer. Non si salva mai.
- **Con la chiave di questo computer:** Admin mostra la chiave pubblica da incollare nel pannello del fornitore, poi «Ho messo la chiave, prova».
- **Con un file di chiave che ho già** (OpenSSH, con la sua frase se è cifrato): il file finisce nel portachiavi.

**L'impronta della VPS:**
- al primo collegamento Admin la mostra: «Impronta della VPS: SHA256:…. Se il fornitore te la mostra, confrontala.»;
- «Sì, è lei» la registra;
- un'impronta diversa, dopo, ferma tutto e lo dice. Non si accetta mai in silenzio.

**La chiave di questo computer:**
- Admin crea una chiave ed25519 per ogni VPS, con il commento `bookeeper-admin@<nome del computer>`;
- la privata sta nel portachiavi;
- la pubblica si aggiunge a `~/.ssh/authorized_keys`, se manca: cartella 700, file 600.

**L'utente:** serve root, o un utente con `sudo` senza password. Altrimenti Admin lo spiega e si ferma.

**Controlli** (`03-controlli.png`). Ogni controllo dà «a posto», oppure il problema con la sua azione. In fondo c'è «Ricontrolla».

- **In casa:**
  - Docker: il comando `docker`, il motore acceso, `docker compose` v2;
  - la porta 7842 libera;
  - lo spazio: almeno 2 GB;
  - il sistema e l'architettura;
  - la condivisione dell'app per computer.
- **Docker manca in casa:**
  - «Serve Docker Desktop. È gratuito per uso personale, per lo studio e per le organizzazioni piccole. Lo installi tu, con il suo programma: io non installo niente senza chiedere.»;
  - «Scarica Docker Desktop» apre la pagina di Docker nel browser;
  - poi «Ho installato Docker, ricontrolla»;
  - nei «Dettagli tecnici»: «Va bene anche un altro motore compatibile con `docker compose`, come Rancher Desktop.»;
  - su Linux il link porta alla guida di Docker Engine.
- **La condivisione dell'app:** se l'app per computer condivide già la libreria sulla 7842, Admin spiega la differenza e propone la porta 7843. Il server in Docker resta acceso anche ad app chiusa.
- **Su una VPS:**
  - il sistema: Debian 12 o 13, Ubuntu 22.04 o 24.04;
  - l'architettura: amd64 o arm64;
  - Docker e `docker compose` v2;
  - le porte 80 e 443, e chi le usa;
  - la porta 7842 su 127.0.0.1;
  - lo spazio: almeno 2 GB;
  - un Bookeeper che c'è già.
- **Docker manca sulla VPS:** sui sistemi elencati Admin offre «Installa Docker» e lo fa solo dopo il tasto. Usa il repository apt ufficiale di Docker, e i comandi sono nei «Dettagli tecnici». Sugli altri sistemi spiega che Docker va installato a mano.
- **C'è già un Bookeeper sulla VPS:** «C'è già un Bookeeper qui: collegalo». La procedura passa al collegamento.

**Indirizzo** (`04-indirizzo.png`).

- **Su una VPS, «Con il mio dominio».** È consigliato e già scelto.
  - Il campo del dominio.
  - Il controllo che il dominio porti all'IP della VPS (ricerca DNS da questo computer).
  - Le porte 80 e 443 libere.
  - Un'email facoltativa per gli avvisi del certificato.
  - Davanti al server lavora Caddy, in un container suo.
- **Su una VPS, «Ho già un server web».** Bookeeper ascolta solo su 127.0.0.1:7842, in HTTP.
  - Admin chiede l'indirizzo pubblico (https://…).
  - Mostra nei «Dettagli tecnici» le righe per Caddy e per nginx.
  - Il server web resta di chi lo gestisce.
- **In casa** non c'è scelta: «In casa: https://192.168.1.20:7842».
  - Se il computer ha più indirizzi, si sceglie quale.
  - La porta si può cambiare se è occupata.
  - Il server usa il suo HTTPS, con un certificato proprio, come la condivisione dell'app. Le app mostrano una frase di verifica al primo collegamento.

**Installazione** (`05-installazione.png`). Ogni passo è una frase, con la spunta quando è fatto. Il passo in corso ha la rotella e, se serve, la `FillBar`.

1. Preparo la cartella di Bookeeper.
2. Scarico Bookeeper Server 2.5.1 dal sito di Bookeeper (31 di 41 MB).
3. Controllo che il file sia quello giusto.
4. Carico l'immagine.
5. Avvio il server (e Caddy).
6. Aspetto il certificato per il dominio (solo con Caddy, fino a 3 minuti).
7. Controllo che risponda.

**Se un passo fallisce:**
- compaiono la frase del problema, «Riprova» e i «Dettagli tecnici»;
- i passi fatti restano fatti;
- il certificato che non arriva spiega le due cause più comuni: il DNS e la porta 80 chiusa.

**Il primo invito** (`06-primo-invito.png`).
- **Cos'è:** il codice di setup del server, dentro un link: `https://<indirizzo>/#/setup?code=XXXX-XXXX-XXXX`. Admin lo chiede al server appena installato.
- **Cosa mostra:**
  - il QR;
  - il link, con «Copia»;
  - «Invia per email»: un `mailto:` con oggetto e testo, senza destinatario.
- **Come si usa:**
  - dal telefono, inquadrando il QR: la pagina nuova del telefono crea la libreria;
  - sul computer, incollando il link in Bookeeper, nella scheda «Crea su un server»;
  - si usa una volta sola.
- **«Il proprietario sei tu? Crea l'account qui»:** un modulo con il nome della libreria, il tuo nome, l'email e la password due volte. Admin crea la libreria e diventa uno dei tuoi dispositivi.
- **Dopo:** il primo invito si ritrova in «Persone e inviti» finché nessuno lo usa.
- **Se il server si riavvia prima che qualcuno lo usi,** il codice vecchio non vale più. Admin ne chiede uno nuovo quando lo mostra di nuovo.

**Fonti.**
- Il campo «Chiave di Google Books (facoltativa)», con:
  - «Prova e salva»;
  - «Salta»;
  - il link «Come si ottiene una chiave».
- Admin prova la chiave sul server con una ricerca vera, e la salva solo se Google risponde.
- **Se la prova va male:**
  - «non vale»: la chiave non si salva;
  - «quota finita»: si salva, perché la chiave è giusta;
  - Google non risponde: Admin chiede se salvarla lo stesso.

**Fatto** (`07-fatto.png`).
- «Il server è pronto», con la versione, poi:
  - con un dominio, l'HTTPS e la sua scadenza;
  - in casa, l'impronta e la frase di verifica.
- «Per le app»: l'indirizzo, con «Copia».
- Il promemoria «Il primo invito non è ancora stato usato · Mostra l'invito».
- «Vai al server».

### Collegare un server che c'è già

**Su una VPS:** Dove, poi Accesso. Poi Admin cerca:
- un container con un'immagine `bookeeper-server`;
- la sua cartella compose (etichetta `com.docker.compose.project.working_dir`), il servizio e l'immagine;
- le variabili, le porte e il volume.

Poi lo racconta: «Ho trovato Bookeeper 2.5.0 in /opt/bookeeper (servizio bookeeper, immagine bookeeper-server:deploy), dietro un server web che non gestisco.» Il tasto è «Collega».

**Cosa fa Admin su un server collegato:**
- tutto, tranne cambiare il server web (se non è il suo Caddy) e il file compose;
- gli aggiornamenti spostano l'etichetta dell'immagine che il compose usa;
- la chiave di Google Books si cambia solo se il compose la legge da `${BOOKEEPER_GOOGLE_BOOKS_KEY}`; altrimenti Admin la mostra e spiega perché non la tocca.

**Su questo computer** la ricerca è la stessa, sul Docker locale.

**Se il server lo aggiorna anche qualcun altro,** per esempio il workflow `vps-deploy`, Admin lo vede dalla versione e lo scrive nella storia: «aggiornato fuori da Admin».

### Dentro un server

**La barra laterale** (224 px, `--bk-chrome`):
- in alto «Tutti i server»;
- il nome col pallino, e sotto dove sta;
- le voci: Panoramica, Aggiornamenti, Persone e inviti, Chiavi delle fonti, Dominio e HTTPS, Accesso, Log;
- in fondo «Impostazioni del server» e «Controllato alle 21:14».

**I segni sulle voci:**
- Panoramica conta i problemi (sfondo `--bk-warn-bg`);
- un pallino ambra segna la voce che ha un problema;
- Aggiornamenti ha un pallino `--bk-accent-control` quando c'è una versione nuova.

**Panoramica** (`08-panoramica.png`, `14-tema-scuro.png`).
- In alto «Due cose da sistemare · il resto va bene», oppure «Va tutto bene», e a destra «Ricontrolla».
- **A sinistra:**
  - «Da sistemare»: i problemi, ognuno con una frase che dice il perché e l'azione;
  - «Novità»: la versione nuova;
  - «Ultime azioni»: il diario di Admin per questo server.
- **A destra,** «Il resto va bene»:
  - Server: «acceso da 3 giorni · 2.5.0»;
  - HTTPS;
  - Disco;
  - Google Books;
  - Accesso SSH;
  - Persone, se Admin ha un account;
  - «Indirizzo per le app», con «Copia».

**Aggiornamenti** (`09-aggiornamento-annullato.png`).
- **In alto:** la versione e il canale. «Canale: Stabile o Beta» si sceglie per ogni server.
- **La versione nuova:** il numero, la data, le note, e «Aggiorna alla 2.5.1».
  - Si conferma con un dialogo normale, senza rosso: «Il server resta spento per circa un minuto. Prima faccio una copia del database.»
  - Non è un'operazione pericolosa: se va male, si torna indietro da soli.
- **Durante:** i passi, come nell'installazione:
  1. Scarico;
  2. Controllo;
  3. Faccio una copia del database;
  4. Avvio il server nuovo;
  5. Controllo che risponda.
  - La scheda nell'elenco mostra la stessa cosa.
- **Se il server nuovo non risponde in 90 secondi:**
  - Admin torna alla versione di prima, con il database di prima;
  - poi scrive: «L'aggiornamento alla 2.5.1 non è riuscito. Il server nuovo non ha risposto entro 90 secondi. Sono tornato alla 2.5.0 con il database di prima: non hai perso niente.»;
  - le azioni sono «Riprova» e «Copia il rapporto».
- **Se anche il ritorno fallisce,** ambra:
  - «Non sono riuscito a tornare alla 2.5.0. Il server è spento. La copia del database è in snapshots/pre-2.5.1.sqlite.»;
  - le azioni sono «Riprova il ritorno» e i «Dettagli tecnici».
- **«Ultimi aggiornamenti»:** gli ultimi 10, dal diario di Admin, con «riuscito», «annullato» o «aggiornato fuori da Admin».
- **Mai da soli:** un aggiornamento parte solo con un tasto.

**Persone e inviti** (`10-persone.png`).
- **Serve un account:** Admin entra nell'API come uno dei dispositivi di un proprietario o di un admin.
- **Senza account,** «Per vedere le persone entra con il tuo account», con due strade:
  - «Accedi»: email e password; se l'email ha più librerie sul server, si sceglie quale;
  - «Usa un codice di collegamento»: il codice creato nell'app, in Dispositivi.
- **Finché la libreria non c'è,** compare la scheda del primo invito, con «Fanne uno nuovo».
- **Inviti in attesa:** il ruolo, chi l'ha creato e quando scade, con «Ritira». Ritirare revoca, quindi chiede la conferma rossa.
- **«Invita qualcuno»:**
  - un dialogo con il ruolo (Admin solo se entri come proprietario, poi Membro e Ospite) e la durata (da 1 a 30 giorni, 7 di serie);
  - poi il link `https://<indirizzo>/#/pair?code=…`, il QR, il codice e «Copia il link»;
  - la nota «Il link si vede solo adesso».
- **Persone:**
  - una riga per persona: le iniziali, il nome, «Tu», l'email (se il ruolo la mostra) o i dispositivi, il ruolo, l'ultima volta;
  - il menu: «Cambia ruolo», «Rendi proprietario» (solo il proprietario, conferma rossa) e «Togli dalla libreria» (conferma rossa);
  - le azioni che l'account non può fare non compaiono. Le regole sono quelle del server.
- **In fondo:** «Entri come Marta Rossi, Proprietario. Bookeeper Admin è uno dei suoi dispositivi.»

**Chiavi delle fonti** (`11-chiavi.png`).
- **Google Books:**
  - lo stato: attiva, non vale più, quota finita, non c'è;
  - le ultime quattro lettere, se Admin conosce la chiave;
  - il campo per una nuova chiave, con «Prova e salva» (la prova è quella delle Fonti);
  - «Togli la chiave», con un dialogo normale, perché si rimette in un attimo.
- **«Fonti senza chiave»:** le altre fonti. Con un account, ognuna ha il suo stato dalle statistiche del server.
- **Su un server collegato** il cui compose non legge la chiave da `.env`, la sezione spiega che la chiave non si cambia da qui.

**Dominio e HTTPS.**
- **Con il Caddy di Admin:**
  - il dominio;
  - il certificato: chi l'ha dato e fino a quando;
  - l'ultimo problema di rinnovo, dal log di Caddy;
  - «Riprova il rinnovo»: riavvia il container di Caddy;
  - «Cambia dominio»: col controllo DNS, poi riscrive Caddyfile e indirizzo pubblico;
  - l'email per gli avvisi.
- **Con un server web non di Admin:** l'indirizzo pubblico, il certificato visto da fuori e le righe di esempio. In cima: «Il server web non lo gestisco io».
- **In casa:** l'impronta del certificato e la frase di verifica.

**Accesso** (`12-accesso.png`).
- **Su una VPS:**
  - l'indirizzo, l'utente e la porta;
  - la chiave di questo computer («ed25519 SHA256:… · nel portachiavi»);
  - l'impronta della VPS, con la data in cui è stata vista.
- **Le azioni:**
  - «Cambia chiave»: ne crea una nuova, la aggiunge, la prova, poi toglie la vecchia;
  - «Entra con la password e rimetti la chiave»;
  - «Usa un'altra chiave».
- **Chiave rifiutata:** il riquadro ambra in cima. Se il server Bookeeper risponde, dice cosa funziona ancora.
- **L'account dell'API,** in casa e sulla VPS: «Entri come Marta Rossi (Proprietario)», con «Esci», oppure «Accedi».

**Log** (`15-log.png`).
- **Cosa mostra:** il log del server e di Caddy delle ultime 24 ore, al massimo 2000 righe.
- **I filtri:**
  - «Tutto» o «Avvisi ed errori»;
  - «Server» e «Caddy»;
  - la ricerca.
- **Le azioni:** «Copia» e «Salva in un file».
- **Prima di mostrarlo, Admin toglie** i codici di setup, i parametri `key=` e le intestazioni `Authorization`. In fondo lo dice.

**Impostazioni del server** (`16-disinstalla.png`).
- **In cima:** il nome nell'elenco.
- **In fondo la zona pericolosa:**
  - «Togli da Bookeeper Admin»: Admin dimentica il server e le sue chiavi, e il server resta acceso;
  - «Disinstalla Bookeeper»: ferma e toglie i container di Bookeeper. La libreria resta, a meno di spuntare «Cancella anche la libreria».
- **Su un server collegato** c'è solo «Togli da Bookeeper Admin».

### Impostazioni di Bookeeper Admin

Si aprono dalla barra del titolo:
- la lingua: sistema, italiano, inglese;
- il tema: sistema, chiaro, scuro;
- gli aggiornamenti di Admin: il canale e «Cerca aggiornamenti»;
- la versione.

### Accessibilità

- **Le schede:** ogni scheda è un `<article>` con il titolo. Il nome del server è un link, «Libreria Rossi, C'è la versione 2.5.1». Le azioni sono bottoni a parte.
- **Lo stato non sta solo nel colore:** la frase dello stato c'è sempre.
- **Il lavoro in corso** si annuncia con una regione `polite`, a ogni passo e non a ogni percentuale.
- **I passi della procedura** sono una lista ordinata, con `aria-current="step"` sul passo in corso.
- Fuoco visibile, contrasto dei token, `prefers-reduced-motion` rispettato.

## Come è fatto

### L'app: `apps/admin`

- **Come `apps/setup`:**
  - Vite e React 19;
  - `@bookeeper/ui` e `@bookeeper/i18n` (namespace propri, italiano e inglese);
  - test con vitest, più `styles.test.ts` e `copy.test.ts`;
  - un ponte con `types.ts`, `tauri.ts` e `mock.ts`. Il mock ha gli scenari `#scenario=` per le catture e i test.
- **Tauri 2:**
  - identificativo `org.bookeeper.admin`, nome «Bookeeper Admin»;
  - finestra 1120×720, minimo 880×600, senza cornice, con i comandi della finestra come l'app;
  - plugin: istanza singola, dialoghi, apertura di link, aggiornamenti.
- **Il codice:** il nativo sta in `apps/admin/src-tauri`, la logica in un crate nuovo, `crates/bookeeper-admin-core`.

### Il nucleo: `crates/bookeeper-admin-core`

- **`store`:** l'elenco dei server in `servers.json`, nella cartella dati di Admin. Senza segreti, con scrittura atomica.
- **`secrets`:**
  - il portachiavi con il servizio `org.bookeeper.admin` (crate `keyring` 3, come l'app);
  - una voce per segreto: `<id>/ssh-key`, `<id>/access`, `<id>/refresh`, `<id>/setup-code`, `<id>/google-key`;
  - se il portachiavi non risponde, Admin lo dice e non salva da altre parti.
- **`host`:** un'interfaccia per eseguire comandi e scrivere file, con due realizzazioni:
  - questo computer: processi e file locali;
  - SSH: crate `russh`, puro Rust, con `ring` come il resto del workspace. Niente OpenSSL.
- **`ssh`:**
  - collegamento con il controllo dell'impronta;
  - password o chiave;
  - creare chiavi ed25519;
  - aggiungere e togliere righe di `authorized_keys`.
- **`docker`:**
  - i controlli;
  - i file compose e Caddyfile, da modelli;
  - caricare, etichettare, avviare, fermare;
  - i log;
  - la ricerca di un Bookeeper esistente.
- **`release`:** legge il manifest dell'immagine dal sito, ne verifica la firma (crate `minisign-verify`) e sceglie l'architettura.
- **`install` e `update`:** le due procedure, a passi che si possono rifare, e salvate a ogni passo.
- **`api`:** il client dell'API del server (`reqwest` con rustls):
  - per un certificato proprio, l'impronta fissata, come l'app per computer;
  - i token stanno solo in Rust e nel portachiavi, mai nella pagina.
- **`status`:** una funzione pura, dai risultati dei controlli alla frase, ai problemi e ai fatti. Ha una tabella di test con ogni stato disegnato.
- **`tls`:** legge dal certificato chi lo ha dato, la scadenza e l'impronta.
- **`redact`:** toglie i segreti dal log.

### La disposizione sulla VPS

Un server installato da Admin vive in `/opt/bookeeper`:
- `.bookeeper-admin.json`: il segno di Admin, con il formato e l'id del server. Senza segno, Admin non tocca la cartella;
- `compose.yaml`: progetto `bookeeper`, servizi `server` e `caddy`;
- `.env` (0600): `BOOKEEPER_GOOGLE_BOOKS_KEY`;
- `Caddyfile`;
- `data/`: è `/data` del server;
- `images/`: le ultime due immagini scaricate.

**Il servizio `server`:**
- immagine `bookeeper-server:current`;
- `BOOKEEPER_TLS=off` e `BOOKEEPER_PUBLIC_URL=https://<dominio>`;
- la chiave da `.env`;
- `restart: unless-stopped` e `mem_limit: 256m`, come oggi.

**Il servizio `caddy`:**
- l'immagine indicata dal manifest;
- le porte 80, 443 e 443/udp;
- il Caddyfile in sola lettura;
- due volumi per certificati e configurazione.

**Il Caddyfile:** il blocco globale con `email` (se data), poi il dominio con `encode zstd gzip` e `reverse_proxy server:7842`.

**Con un server web non di Admin:** non c'è il servizio `caddy`, e il server pubblica `127.0.0.1:7842:7842`.

**In casa:**
- i file stanno nella cartella dati di Admin, `servers/<id>/`;
- il progetto si chiama `bookeeper-<id corto>`;
- un volume Docker con nome;
- `BOOKEEPER_TLS=self` e la porta `7842:7842` su tutte le interfacce;
- `BOOKEEPER_MDNS=off`, perché dentro Docker Desktop l'annuncio non esce dalla macchina virtuale.

### L'immagine del server sul sito

- **In `release.yml`,** il lavoro `docker` esporta anche le immagini per `linux/amd64` e `linux/arm64`:
  - da `Dockerfile.release`, con l'etichetta `bookeeper-server:<versione>`;
  - in `bookeeper-server-<v>-linux-<arch>.tar.gz`.
- **Il manifest `server-manifest.json`:**
  - versione, data, note;
  - `caddy_image`;
  - per ogni architettura: file, dimensione, SHA-256.
- **La firma:** la chiave degli aggiornamenti di Tauri firma il manifest, in `server-manifest.json.sig`.
- **La pubblicazione** carica su R2:
  - in `v2/server/<v>/`: le immagini, il manifest e la firma;
  - i puntatori `v2/server/stable.json` e `v2/server/beta.json`, `{version, manifest}`, senza cache.
  - Si tengono le ultime tre versioni, più quelle puntate, come per le app.
  - Le immagini non si copiano sulla VPS.
- **Admin:**
  - verifica la firma con la chiave pubblica degli aggiornamenti, la stessa dell'app, data al momento della compilazione;
  - rifiuta i manifest senza firma, e le versioni più vecchie di quella che gira;
  - controlla lo SHA-256 dell'immagine: sulla VPS con `sha256sum`, in casa da sé.
- **Caddy** arriva da Docker Hub, con la versione fissata in `caddy_image`. Solo l'immagine del server arriva dal nostro sito.

### L'aggiornamento

1. Scarica l'immagine (sulla VPS con `curl`, in casa la scarica Admin) e ne controlla lo SHA-256.
2. `docker load` dà `bookeeper-server:<v>`.
3. Il server stesso fa la copia del database (comando `snapshot`, nel container che gira): `snapshots/pre-<v>.sqlite`.
4. L'immagine di adesso prende anche l'etichetta `bookeeper-server:previous`, la nuova prende quella che il compose usa, e `docker compose up -d server`.
5. Admin aspetta fino a 90 secondi una risposta di `/api/v1/health` con la versione nuova.
6. **Se non arriva:**
   - il server si ferma e `previous` torna all'etichetta del compose;
   - `restore-snapshot` rimette il database, con l'immagine vecchia;
   - il server riparte, e Admin aspetta la risposta della versione vecchia.
7. Ogni passo si scrive nel diario del server. Se Admin si chiude a metà, alla riapertura riprende dal passo scritto: controlla, e se serve torna indietro.
8. Si tengono le ultime due immagini e le ultime tre copie del database.

### Il primo invito e l'accesso all'API

- **Il primo invito** è il codice di setup:
  - Admin lo chiede al server con `bookeeper-server setup-code`, dentro il container;
  - lo tiene nel portachiavi, con l'ora d'avvio del container;
  - se il container è ripartito, il codice è vecchio e Admin ne chiede uno nuovo.
- **Admin entra nell'API come un dispositivo** (`device_kind: desktop`, nome «Bookeeper Admin su <computer>`). Ci entra in uno di tre modi:
  - creando la libreria («Crea l'account qui»: `POST /api/v1/setup`);
  - con email e password (`/auth/libraries`, poi `/auth/login`);
  - con un codice di collegamento (`/pairing/redeem`).
- Nessuna credenziale speciale sul server.
- I token si rinnovano come nell'app.

### Le app accettano il primo invito

- **Telefono:** una pagina nuova, `#/setup?code=…`, «Crea la tua libreria».
  - I campi: nome della libreria, il tuo nome, email, password due volte.
  - Il codice arriva dal link e non si mostra intero.
  - Chiama `POST /api/v1/setup` con `device_kind: mobile` ed entra come proprietario.
  - Se la libreria c'è già, dice di chiedere un invito.
- **Computer:** nella scheda «Crea su un server», il campo dell'indirizzo accetta il link intero, e il codice va nel suo campo da solo.

### Il server: tre comandi nuovi

- **`bookeeper-server snapshot --to <file>`:** `VACUUM INTO` del database nel file. Rifiuta un file che esiste già.
- **`bookeeper-server restore-snapshot --from <file>`:**
  - funziona solo a server fermo: prova un lucchetto esclusivo sul database e, se non lo ottiene, si ferma;
  - mette la copia al posto di `bookeeper.sqlite` e toglie `-wal` e `-shm`;
  - tiene il database sostituito come `bookeeper.sqlite.replaced-<ora>`.
- **`bookeeper-server check-source google`:**
  - legge `BOOKEEPER_GOOGLE_BOOKS_KEY` e fa una ricerca vera;
  - stampa una riga JSON: `{"source":"google","status":"ok|invalid_key|quota|unreachable|not_configured"}`.
- **Come Admin prova una chiave nuova:**
  - la scrive in un file temporaneo 0600;
  - lancia `docker run --rm --env-file <file> bookeeper-server:current check-source google`;
  - poi cancella il file.
  - Così la chiave non passa mai da una riga di comando.

### I segreti

- **Dove stanno:** solo nel portachiavi del sistema. Sulla VPS la chiave di Google Books sta in `.env` (0600), come oggi, e ci arriva dallo standard input.
- **Cosa la pagina vede:** il codice di setup e i codici d'invito, solo mentre li mostra. Mai le chiavi SSH, i token o la chiave di Google.
- **I «Dettagli tecnici»** mostrano i comandi con i segreti sostituiti da «‹segreto›».
- **La password SSH** resta in memoria solo per il collegamento, poi si cancella (`zeroize`).

### Rilascio e aggiornamenti di Admin

- **`release.yml`** costruisce Admin sulla stessa matrice dell'app:
  - Windows NSIS, macOS DMG, Linux AppImage e deb;
  - con i pacchetti firmati per gli aggiornamenti.
- **Su R2:**
  - `v2/admin/files/<v>/` e `v2/admin/{stable,beta}/latest.json`;
  - gli installer in `v2/downloads/<v>/`;
  - nell'indice dei download, la voce `admin`.
- **La versione** è quella del workspace: questa fase esce come 2.6.0.
- **Gli script di versione** contano anche `apps/admin`.
- **Il sito:** lo aggiorna la sessione della homepage, dopo il rilascio.

## Scelte mie, da controllare

- **Il primo invito è il codice di setup in un link.** Per usarlo dal telefono serve la pagina nuova, che fa parte di questa fase.
- **Admin entra nell'API come dispositivo** del proprietario o di un admin, senza una chiave speciale sul server.
- **Un solo server su questo computer.**
- **Caddy in un container accanto al server,** non quello di sistema.
- **Il server di casa usa il suo HTTPS,** come la condivisione dell'app.
- **Caddy da Docker Hub,** con la versione fissata nel manifest.
- **Docker installato da Admin** solo sulle VPS Debian e Ubuntu, e solo col tasto.
- **Gli aggiornamenti non partono mai da soli.**
- **Le schede in ordine alfabetico,** ferme.
- **La condivisione dell'app non si gestisce da Admin.** Admin la riconosce solo per non litigare sulla porta 7842.
- **Il rosso solo nelle conferme:** un server che non risponde è ambra, come vuole `DESIGN.md`.

## Lasciato al costruttore

- Le icone nuove del kit (server, nuvola, monitor, terminale, scudo, disco), dal disegno di Lucide come le altre.
- I tempi esatti dei controlli, entro i limiti scritti qui.
- Il testo delle righe di esempio per nginx e Caddy di sistema.
