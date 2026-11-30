Leggi prima `docs/forge/fase-14b/CONTRATTO.md` e `docs/forge/fase-14/CONTRATTO.md` (§13). Guarda `docs/superpowers/specs/2026-11-30-bookeeper-admin/08-panoramica.png`, `09-…`, `14-tema-scuro.png`, `15-log.png` e `16-disinstalla.png`, con i loro HTML. Guarda anche come l'app per computer fa barra laterale e barra del titolo: `apps/desktop/src/shell/Shell.tsx`, `Sidebar.module.css`, `TitleBar.module.css`.

# Admin: la finestra dentro un server, la Panoramica e i suoi dettagli

## Cosa fare

1. **La finestra dentro un server.** È il punto più grande della revisione. Oggi il guscio dipinge `--bk-chrome` su tutta la larghezza, «Impostazioni» sta sopra il contenuto, e il titolo dell'area arriva a 10 px dalla barra.
   - Fai come dice il contratto 14B, in `src/shell/*` e `src/server/ServerLayout.*`.
   - Il titolo parte a 60 px dall'alto.
   - La barra del contenuto si trascina (`data-tauri-drag-region`), e i comandi della finestra ci restano.
2. **Il certificato in «Da sistemare»** (`OverviewArea`, `admin.json`): titolo e testo dal contratto 14B, secondo `reason`.
3. **«Il resto va bene»:** una riga non compare se la sua area ha un problema in «Da sistemare»:
   - HTTPS con `certExpiring`;
   - Google Books con `googleInvalid` e `googleQuota`;
   - Server con `serverStopped` e `vpsDown`;
   - Accesso SSH con `keyRefused` e `hostKeyChanged`;
   - Disco con `diskLow`.
   - Le date in minuscolo: «valido fino al 6 dicembre».
4. **Il ruolo «Admin»** in `admin.json` (it ed en), al posto di «Amministratore».
5. **Il ritorno fallito** (`UpdatesArea`): il nome della copia del database ora ha anche l'ora (`pre-<v>-<AAAAMMGGThhmmssZ>.sqlite`). La pagina non lo ricostruisce più dalla versione: «La copia del database è al sicuro sul server, nella cartella snapshots.»
6. **Il dialogo di disinstallazione** (`ServerSettingsArea`): il fuoco iniziale va su «Annulla». Il titolo resta scuro, con l'icona e il bordo rossi del kit: non cambiarlo.
7. **I filtri del log** (`LogsArea`): «Server» e «Caddy» si vedono premuti quando le loro righe sono mostrate.
8. **Il test delle rotte** (`src/app/App.test.tsx`) segue la nuova barra, se serve.
9. **Gli scenari `overview` e `dark`** (`src/bridge/scenarios/`): il problema `certExpiring` ha `reason: 'port80'` e `days: 6`, come lo schizzo `08`.

## Test

- `src/server/ServerLayout.test.tsx`: dentro un server non c'è «Impostazioni» di Admin, e la barra ha i comandi della finestra.
- `src/shell/TitleBar.test.tsx`: fuori dai server c'è la barra intera con il segno e «Impostazioni».
- `src/server/areas/overview/OverviewArea.test.tsx`:
  - `cert_problem_text_follows_the_reason` (le cinque ragioni);
  - `rest_is_fine_leaves_out_the_problem_rows`.
- `src/server/areas/updates/UpdatesArea.test.tsx`: la frase nuova del ritorno fallito.
- `src/server/areas/settings/ServerSettingsArea.test.tsx`: `the_uninstall_dialog_focuses_cancel`.
- `src/server/areas/logs/LogsArea.test.tsx`: i filtri premuti.

## Acceptance criteria

- `npm test -w @bookeeper/admin` e `npm test -w @bookeeper/i18n` passano.
- Con `npm run dev -w @bookeeper/admin`, `#scenario=overview`, `#scenario=dark`, `#scenario=logs` e `#scenario=uninstall` somigliano agli schizzi `08`, `14`, `15` e `16` a 1120×720: barra laterale fino in cima, titolo a 60 px, niente a capo nell'indirizzo.
