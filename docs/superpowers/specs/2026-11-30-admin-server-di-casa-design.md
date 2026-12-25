# Bookeeper Admin: il server di casa (fase 15) — design

Data: 2026-11-30. Stato: approvato dal proprietario («everything correct, start implementing»). Il piano di lavoro è in `docs/forge/fase-15/`.

Bookeeper Admin installa e gestisce Bookeeper anche su un server di casa: un NAS Synology o un piccolo computer Debian, Raspberry Pi compreso. Il server è sempre acceso, e Admin lo raggiunge con SSH dal computer di famiglia.

## Perché

Molte famiglie hanno già un NAS in casa, sempre acceso. Diventa il server Bookeeper della famiglia: le app del telefono e del computer si collegano lì, e nessun computer deve restare acceso.

## Decisioni del proprietario

- **Approccio C:** un posto generale, «Su un server di casa», con un profilo per ogni sistema.
- **Primo passo:** la base, Synology DSM e Debian/Ubuntu/Raspberry Pi OS. TrueNAS SCALE, Unraid, QNAP e OpenMediaVault vengono dopo, uno alla volta.
- **Permessi (opzione 1):** dove `sudo` chiede la password, Admin la chiede una volta e mette una regola solo per Docker.
  - La password non si salva mai.
  - Se un aggiornamento del sistema toglie la regola, Admin chiede di nuovo la password per rimetterla.
- **Il resto della proposta, confermato («everything correct»):**
  - su DSM, Admin non installa Docker: Container Manager arriva dal Centro pacchetti;
  - servono DSM 7.2.1 e Container Manager 24, o versioni più recenti;
  - la libreria sta nella cartella condivisa `docker`;
  - in casa, le app usano l'HTTPS del server e la frase di verifica;
  - fuori casa è un passo facoltativo e guidato.
- **Risposte del 25 dicembre 2026.** Dove il resto del documento dice altro, valgono queste:
  - **Fuori casa viene dopo.** Questo passo installa solo l'indirizzo di casa. Escono da questo passo: «Anche da fuori casa», Caddy su Debian, il controllo del dominio su DSM.
  - **Una copia al giorno.** Il server scrive ogni giorno una copia coerente del database in `data/copie/`, e tiene le ultime. Hyper Backup, o qualunque copia di file, salva quella e non il database aperto.
  - **DSM esce come «beta».** Non c'è un Synology vero per provarlo. Il profilo DSM porta la scritta «beta» finché una prova su un NAS vero non passa.

## Obiettivi

1. Installare Bookeeper su un Synology o su un computer Debian di casa, senza scrivere un comando.
2. Collegare un Bookeeper che c'è già su quelle macchine.
3. Tutto il resto come per gli altri server: aggiornamenti con il ritorno indietro, log, persone e inviti, chiavi, stato.
4. Su Synology, la libreria sta nella cartella condivisa `docker`, così Hyper Backup la copia con il resto del NAS.
5. Il permesso di Admin vale solo per Docker.

## Non obiettivi

- **Altri sistemi:** TrueNAS SCALE, Unraid, QNAP e OpenMediaVault sono passi successivi.
- **Le impostazioni di DSM:** Admin non installa pacchetti di DSM e non cambia proxy inverso, certificati, DDNS o firewall. Guida e controlla.
- **ARM a 32 bit (armv7):** Container Manager non c'è, e non abbiamo l'immagine.
- **La scoperta sulla rete (mDNS):** resta spenta, come per «Su questo computer».
- **Copie di sicurezza da Admin:** non entrano in questo passo. La copia al giorno la fa il server, da solo.
- **L'accesso da fuori casa:** è un passo successivo.

## Anti-obiettivi

Sarebbe un fallimento anche se funziona:

- salvare la password del server di casa, anche nel portachiavi;
- scriverla nei log, nei «Dettagli tecnici» o nel diario;
- una regola `sudo` più larga del solo programma `docker`;
- scrivere nella partizione di sistema di DSM (`/opt`, `/usr`, `/etc`), tranne il file della regola;
- toccare le porte e il server web di DSM (80, 443, 5000, 5001);
- cambiare il comportamento di «Su questo computer» e «Su una VPS».

## I fatti dei due sistemi

### Synology DSM

- **Versione:** si legge in `/etc.defaults/VERSION` (`os_name="DSM"`, `productversion="7.2.1"`, `buildnumber`). Serve DSM 7.2.1 o più recente.
- **Docker:** è il pacchetto Container Manager.
  - La sua versione è in `/var/packages/ContainerManager/INFO` (`version="24.0.2-1543"`).
  - `docker compose` da riga di comando arriva con la 24.0.2-1542, che vuole DSM 7.2.1.
  - Il programma è `/usr/local/bin/docker`, fuori dal PATH di una sessione SSH non interattiva.
- **Processori:** x86_64 (serie Plus) e alcuni ARMv8 (DS223, DS420j, DS220j, DS120j). Le nostre immagini amd64 e arm64 li coprono.
- **sudo:** chiede la password agli amministratori. DSM 7 legge `/etc/sudoers.d/` (`#includedir`). Il nome di un file lì non deve avere punti.
- **Dischi:** la partizione di sistema è piccola. I dati stanno sui volumi (`/volume1`, …). Container Manager crea la cartella condivisa `docker`.
- **SSH con chiave:** serve il servizio «Home utente» di DSM, e la cartella home non deve essere scrivibile dal gruppo o dagli altri.
- **Porte:** il server web di DSM tiene 80 e 443, l'interfaccia di DSM 5000 e 5001.
- **Fuori casa:** il proxy inverso di DSM (Pannello di controllo › Portale di accesso › Avanzate › Proxy inverso) e il suo certificato Let's Encrypt, anche con un indirizzo DDNS gratuito `nome.synology.me`.

### Debian, Ubuntu, Raspberry Pi OS

- **Versioni:** come per la VPS, Debian 12 e 13, Ubuntu 22.04 e 24.04. Raspberry Pi OS a 64 bit è Debian (`ID=debian`).
- **sudo:** Debian e Ubuntu chiedono la password. Raspberry Pi OS 6.2 (Trixie) la chiede sulle installazioni nuove; quelle più vecchie spesso no.
- **Docker:** Admin lo installa dal deposito ufficiale, come sulla VPS. Il programma è `/usr/bin/docker`.

## Approcci

- **A. Un posto «Su un NAS Synology» con un profilo DSM.** Chiaro per chi cerca «il NAS», ma solo Synology.
- **B. Riconoscere DSM dentro «Su una VPS».** Meno interfaccia, ma la cornice della VPS (dominio, Caddy, «si apre da ovunque») è sbagliata per un server di casa. Scartato.
- **C. Un posto generale «Su un server di casa», con un profilo per sistema.** Più largo: ogni sistema ha le sue sorprese e va provato davvero.

**Scelto dal proprietario: C, a passi.**

1. La base, DSM e la famiglia Debian (questo documento).
2. TrueNAS SCALE.
3. Unraid.
4. QNAP e OpenMediaVault, se qualcuno li chiede.

## Il design

### 1. Il posto

- «Dove» ha una terza scheda: «Su un server di casa — Un NAS o un piccolo computer sempre acceso, in casa. Lo raggiungo con SSH.»
- Il record ha `place: homeServer`, il bersaglio SSH come la VPS (indirizzo, porta, utente) e il profilo riconosciuto.
- Nell'elenco: «Server di casa · <indirizzo>».
- **Passi dell'installazione:** gli stessi della VPS. Dove → Accesso → Controlli → Indirizzo → Installazione → Il primo invito → Fonti → Fatto.
- **Passi del collegamento:** Dove → Accesso → Ho trovato → Fatto.
- **Accesso:** le tre vie della VPS e l'impronta del server.
  - Su un server di casa «la chiave nel pannello del fornitore» non esiste. Il testo consiglia «Con la password»: serve una volta, per mettere la chiave di questo computer.
  - Su DSM, mettendo la chiave, Admin toglie alla cartella home il permesso di scrittura del gruppo e degli altri (`chmod go-w ~`). Se la home non c'è, spiega come attivare «Home utente».

### 2. Il riconoscimento del sistema

- Dopo l'accesso, Admin legge senza `sudo`:
  1. `/etc.defaults/VERSION`;
  2. `/etc/os-release`;
  3. `uname -m`;
  4. `id -un`, `id -u` e `id -g`.
- DSM diventa il profilo `dsm`, Debian/Ubuntu/Raspberry Pi OS supportati il profilo `debian`.
- Qualsiasi altro sistema: «Questo sistema non è ancora supportato», con il nome letto.
- Il profilo si salva nel record e si rilegge a ogni collegamento.

### 3. Il profilo

Un profilo dice, per il suo sistema:

- come riconoscerlo, e le versioni accettate;
- dove sta `docker` (percorso assoluto) e come si prova `docker compose`;
- come si ha Docker se manca:
  - DSM: la guida a Container Manager;
  - Debian: lo installa Admin;
- la cartella del server:
  - DSM: `<cartella condivisa docker>/bookeeper`, trovata con `ls -d /volume*/docker`;
  - Debian: `~/bookeeper` per un utente, `/opt/bookeeper` per root;
- le porte del sistema da lasciare stare (DSM: 80, 443, 5000, 5001);
- la via per fuori casa:
  - DSM: il proxy inverso di DSM;
  - Debian: Caddy, con le porte del router.

Nel nucleo il profilo è un tipo (`HomeProfile`) con una funzione per ogni domanda. Un sistema nuovo è un profilo nuovo, senza toccare il resto.

### 4. I permessi

- Se l'utente è `root`, niente `sudo`.
- Altrimenti Admin prova `sudo -n <docker> version`. Se `sudo` vuole la password, il controllo «Permessi per Docker» è un problema, con un riquadro:
  - «Mi serve la password di <utente> una volta, per una regola che vale solo per Docker. Non la salvo.»
  - un campo per la password e il tasto «Dai il permesso».
- **La regola:** il file `/etc/sudoers.d/bookeeper-admin`, con `<utente> ALL=(root) NOPASSWD: <docker>`, permessi 0440, di root.
  1. Admin la scrive in un file temporaneo dell'utente.
  2. La prova con `visudo -cf`.
  3. La mette al suo posto con `install`.
  4. Toglie il file temporaneo e prova `sudo -n <docker> version`.
  - Ogni comando con la password usa `sudo -S -p ''`, con la password su stdin.
- **Tutto il resto** (cartelle, file, download, controlli) va come l'utente, senza `sudo`: la cartella del server è sua.
- **La regola sparita:** se un comando `docker` trova `sudo` che chiede la password, l'errore è `sudo_rule_missing`. La Panoramica mostra «Il permesso per Docker non c'è più» con «Rimetti il permesso», che chiede la password allo stesso modo.
- **Debian senza Docker:** il riquadro chiede la password una volta, per «Installa Docker e dai il permesso». Admin installa Docker dal deposito ufficiale con `sudo -S`, poi mette la regola.
- **La password:** vive solo in memoria, per quei comandi. Non va mai nei log, nei «Dettagli tecnici», nel record o nel portachiavi.

### 5. La disposizione

- **La cartella del server** (vedi il profilo) è dell'utente, e contiene:
  - `compose.yaml`;
  - `.env` (0600);
  - `.bookeeper-admin.json`, il segno di Admin;
  - `data/`, la libreria;
  - `images/`, le immagini scaricate.
- **`compose.yaml` del server di casa:** come quello di «Su questo computer», con queste differenze:
  - `user: "<uid>:<gid>"` dell'utente;
  - `./data:/data` al posto del volume;
  - la porta scelta, su tutte le interfacce;
  - `BOOKEEPER_TLS: self` e `BOOKEEPER_MDNS: "off"`.
- **Perché:** i file della libreria sono dell'utente. Hyper Backup li copia, e Admin li legge e li toglie senza `root`.
- **Debian con «fuori casa»:** si aggiunge Caddy come sulla VPS, con le porte 80 e 443 sul computer.

### 6. I controlli

Nell'ordine:

1. Sistema;
2. Processore;
3. Permessi per Docker;
4. Docker (su DSM, Container Manager);
5. Docker Compose;
6. Cartella (su DSM, la cartella condivisa `docker`);
7. Porta 7842;
8. Spazio;
9. Bookeeper già presente.

I riquadri dei problemi:

- **DSM senza Container Manager, o troppo vecchio:** «Serve Container Manager», con i passi (Centro pacchetti › Container Manager › Installa o Aggiorna) e «Ricontrolla».
- **DSM senza la cartella condivisa `docker`:** «Serve la cartella condivisa docker». Di solito la crea Container Manager; altrimenti Pannello di controllo › Cartella condivisa › Crea «docker».
- **Porta occupata:** «Usa la porta 7843», come in casa.
- **Bookeeper già presente:** «Collegalo», che passa davanti agli altri riquadri, come la correzione della 2.6.1.

### 7. L'indirizzo

- **Di serie, «In casa»:** `https://<IP del server>:<porta>`, con l'HTTPS del server e la frase di verifica.
  - L'IP è quello a cui Admin si è collegato con SSH.
  - Se l'utente ha scritto un nome, il suo indirizzo IPv4.
- **«Anche da fuori casa»,** facoltativo:
  - **DSM:**
    1. Una guida con i valori da scrivere nel proxy inverso di DSM (origine `HTTPS <dominio> 443`, destinazione `HTTPS localhost <porta>`) e con il certificato.
    2. «Controlla» prova da questo computer `https://<dominio>/api/v1/health`, con un certificato valido.
    3. Se riesce, l'indirizzo per le app diventa il dominio.
  - **Debian:** Caddy con il dominio, come sulla VPS. Il testo dice che il router deve inoltrare le porte 80 e 443 a questo computer, e che il dominio deve puntare all'indirizzo pubblico di casa.

### 8. Collegare un server che c'è già

- Come sulla VPS: `docker ps` (con il permesso per Docker) trova un container con l'immagine `bookeeper-server`, e Admin legge la sua disposizione.
- Se la cartella del server non è scrivibile dall'utente, Admin la gestisce solo con Docker:
  - le immagini scaricate vanno in `<cartella condivisa docker>/bookeeper-admin/images` (DSM) o in `~/.bookeeper-admin/images` (Debian);
  - la chiave di Google non si cambia da qui («Questo server legge la chiave da un'altra parte»).

### 9. Il resto

- Aggiornamenti, log, persone e inviti, chiavi, stato e disinstallazione usano lo stesso codice. Cambiano solo i permessi (`sudo` solo per `docker`) e il programma `docker` con il percorso assoluto.
- Disinstallare con «togli anche i dati» toglie la cartella del server come l'utente: i file sono suoi.

### 10. L'interfaccia

- È lo stesso mondo di Admin (`DESIGN.md`, sezione «Bookeeper Admin»). Gli unici pezzi nuovi sono i riquadri dei controlli e la guida al proxy di DSM.
- Testi in italiano e in inglese.
- I «Dettagli tecnici» mostrano i comandi, mai la password.

Il riquadro dei permessi, in testo:

```
┌ Permessi per Docker ─────────────────────────────────────────┐
│ Mi serve la password di mario una volta, per una regola che   │
│ vale solo per Docker. Non la salvo.                           │
│ Password di mario  [••••••••••          ]   [Dai il permesso] │
└───────────────────────────────────────────────────────────────┘
```

La guida al proxy di DSM, in testo:

```
Anche da fuori casa  (facoltativo)
1. In DSM apri Pannello di controllo › Portale di accesso › Avanzate › Proxy inverso › Crea.
2. Origine:       HTTPS · libri.nome.synology.me · 443
   Destinazione:  HTTPS · localhost · 7842
3. In Sicurezza › Certificato, assegna a libri.nome.synology.me il certificato Let's Encrypt.
Dominio  [libri.nome.synology.me        ]   [Controlla]
```

## Cosa resta al costruttore

- La forma esatta dei tipi, dei comandi e dei testi è fissata nel contratto della fase 15 (`docs/forge/fase-15/CONTRATTO.md`).
- I nomi dei file e delle funzioni nel nucleo, nel rispetto dei moduli di oggi.

## Come si prova

- **Test del nucleo con `FakeHost`, per i due profili:**
  - il riconoscimento;
  - i controlli;
  - la regola `sudo`, con la password su stdin e mai nei comandi mostrati;
  - l'installazione, il collegamento, l'aggiornamento;
  - la regola sparita.
- **Una prova vera della regola `sudo`** su un `sshd` di prova con Debian, in questo contenitore.
- **Un Synology vero:** alla fine, se il proprietario ne ha uno e con il suo permesso.
