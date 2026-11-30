Leggi prima `docs/forge/fase-14/CONTRATTO.md` (§2, §13), il brief `apps/admin/.impeccable/surfaces/src-main-tsx.md`, la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md` («Dentro un server», «Panoramica», «Aggiornamenti», «Log», «Impostazioni del server»), `DESIGN.md` («Zona pericolosa») e gli schizzi `08-panoramica.png`, `09-aggiornamento-annullato.png`, `14-tema-scuro.png`, `15-log.png`, `16-disinstalla.png`.

# Admin: dentro un server, Panoramica, Aggiornamenti, Log e Impostazioni

## Cosa fare

### `src/server/ServerLayout.tsx`

Riempi lo stub: barra laterale e contenuto con `<Outlet />`.
- **La barra laterale,** come quella di `apps/desktop/src/shell/Sidebar.module.css`: 224 px, `--bk-chrome`, padding 16/12, voci di 36 px, la voce attiva su `--bk-surface` con `--bk-shadow-1`.
  - In alto, «Tutti i server» con la freccia → `/`.
  - Il nome (Lora 18) col `StatusDot`, e sotto dove sta (12 px, `--bk-text-faint`).
  - Le voci, ognuna con la sua icona: Panoramica, Aggiornamenti, Persone e inviti, Chiavi delle fonti, Dominio e HTTPS, Accesso, Log. Sono `NavLink` verso `/server/:id/<area>`.
  - In fondo «Impostazioni del server» e «Controllato alle 21:14» (l'ora di `status.checkedAt`).
- **`src/server/marks.ts`: `marks(status, update)`.** Dà il segno di ogni voce:
  - Panoramica: il conteggio dei problemi, su `--bk-warn-bg` in `--bk-warn-strong`;
  - un pallino ambra sulla voce del problema: `certExpiring` → domain; `googleInvalid` e `googleQuota` → keys; `keyRefused` e `hostKeyChanged` → access; `updateRolledBack` e `rollbackFailed` → updates; `serverStopped` → logs;
  - Aggiornamenti: un pallino `--bk-accent-control` quando c'è una versione nuova e nessun problema suo.
- **Il titolo dell'area** è un `PageTitle`. Il contenuto ha padding 8/32/32, come l'app.

### `OverviewArea` (`08`, `14`)

- **`PageTitle` «Panoramica»:** sotto, «Due cose da sistemare · il resto va bene», oppure «Va tutto bene»; a destra «Ricontrolla» (`secondary`, `serverCheck`).
- **Due colonne** (1,25fr e 1fr; una sola sotto i 960 px di finestra).
- **A sinistra:**
  - «Da sistemare» (`SectionTitle`): i problemi in un `Panel`. Ogni riga ha l'icona in un quadrato `--bk-warn-bg`, il titolo e il testo (`admin.problems.*`) e i bottoni: l'azione (`kit/actions.ts`; `primary` per la prima riga) e, dove ha senso, «Dettagli tecnici» o «Cosa controllare» (`ghost`);
  - «Novità»: la versione nuova, con l'icona su `--bk-ok-bg`, le note in una riga e «Aggiorna» → `?confirm=`;
  - «Ultime azioni»: `journal`, col `Tag` («riuscito», «annullato») e l'ora.
- **A destra,** «Il resto va bene», oppure «Tutto va bene» se non ci sono problemi: righe con l'icona in `--bk-ok-strong`:
  - Server: «acceso da 3 giorni · 2.5.0»;
  - HTTPS;
  - Disco: «395 GB liberi su 480»;
  - Google Books;
  - Accesso SSH: «chiave di questo computer»;
  - Persone;
  - «Indirizzo per le app» con il `CopyField`.
  - Una riga senza dato non compare.
- **Un'operazione in corso** mostra in cima la sua `StepList` e i `TechDetails` (`useLiveOp`).

### `UpdatesArea` (`09`)

- **`PageTitle` «Aggiornamenti»,** sotto «Versione 2.5.0 · canale stabile». Il canale è un `Select` (`serverSetChannel`).
- **La versione nuova** (`releaseInfo`): un `Panel` con il numero, la data, le note e «Aggiorna alla {v}».
- **La conferma** è un `Dialog` normale, senza rosso: «Il server resta spento per circa un minuto. Prima faccio una copia del database.» → `updateRun`. `?confirm=<versione>` apre la conferma da sola.
- **Durante:** `StepList` con Scarico, Controllo, Faccio una copia del database, Avvio il server nuovo e Controllo che risponda, più `TechDetails`.
- **Annullato** (`09`): il riquadro con l'icona del ritorno su `--bk-warn-bg`, il titolo, la frase della specifica, «Riprova» e «Copia il rapporto» (copia le righe tecniche), e i dettagli aperti.
- **Il ritorno fallito:** la frase della specifica e «Riprova il ritorno» (`rollbackRetry`).
- **«Ultimi aggiornamenti»** (`updateHistory`): il `Tag` (riuscito `acc`, annullato `warn`, fuori da Admin neutro), «2.4.1 → 2.5.0», la data e la durata.

### `LogsArea` (`15`)

- **`PageTitle` «Log»,** «Server e Caddy · ultime 24 ore»; a destra «Copia» e «Salva in un file» (`pickSavePath`, poi `logsSave`).
- **I filtri** sono `PillTabs` del kit: «Tutto» / «Avvisi ed errori», e «Server» / «Caddy» (solo se Caddy è di Admin). Più la ricerca.
- **Le righe** in monospazio su `--bk-surface`: l'ora, il livello e il testo. Avvisi ed errori in `--bk-warn-strong`, gli errori in grassetto: mai il rosso.
- **Sotto:** «Il log non contiene chiavi, password o codici d’invito: li tolgo prima di mostrarlo.»

### `ServerSettingsArea` (`16`)

- **«Nome nell'elenco»** (`serverRename`).
- **In fondo la `DangerZone` del kit:**
  - «Togli da Bookeeper Admin»;
  - «Disinstalla Bookeeper», solo per i server installati.
  - Ogni comando apre la conferma rossa (`Dialog tone="danger"`), con la conseguenza. Quella della disinstallazione ha la scelta «Cancella anche la libreria», non spuntata.
- **Dopo:** `serverForget` o `serverUninstall`, poi `/`.

**Il test delle rotte** (`apps/admin/src/app/App.test.tsx`, dell'impalcatura) aspettava i titoli degli stub. Con la barra laterale e le aree vere, aggiornalo: registra un server nel mock, controlla che `/server/<id>` vada a `overview`, che un'area sconosciuta vada a `overview`, e che un server che non c'è riporti a `/`.

**Copia** in `aserver.json`. **Scenari:** `overview` (08), `rolled-back` (09), `logs` (15), `uninstall` (16, col dialogo aperto: `?confirm=uninstall` nell'area), `dark` (14: la Panoramica con tutto a posto, `theme: 'dark'`), `updating` (`live` al passo `switch`).

## Test

- `src/server/marks.test.ts`: ogni problema segna la voce giusta; Aggiornamenti ha il pallino verde solo senza i suoi problemi.
- `src/server/ServerLayout.test.tsx`: voci, voce attiva, segni, «Tutti i server», l'ora del controllo.
- `src/server/areas/overview/OverviewArea.test.tsx`:
  - problemi in ordine con le loro azioni;
  - «Va tutto bene»;
  - «Ricontrolla»;
  - operazione in corso.
- `src/server/areas/updates/UpdatesArea.test.tsx`:
  - conferma senza rosso;
  - `?confirm=` apre la conferma;
  - aggiornamento riuscito;
  - annullato con «Riprova»;
  - ritorno fallito con «Riprova il ritorno»;
  - storia.
- `src/server/areas/logs/LogsArea.test.tsx`: filtri, ricerca, «Copia», «Salva in un file».
- `src/server/areas/settings/ServerSettingsArea.test.tsx`:
  - rinomina;
  - conferma rossa con la casella non spuntata;
  - «Togli da Bookeeper Admin»;
  - un server collegato non ha «Disinstalla».

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm run typecheck -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa.
- Gli scenari `overview`, `rolled-back`, `logs`, `uninstall` e `dark` somigliano a `08`, `09`, `15`, `16` e `14` a 1120×720.
