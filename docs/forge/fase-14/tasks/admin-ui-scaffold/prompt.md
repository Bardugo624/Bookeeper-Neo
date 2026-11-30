Leggi prima `docs/forge/fase-14/CONTRATTO.md` (soprattutto §1, §2, §13) e la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md`. Guarda gli schizzi in `docs/superpowers/specs/2026-11-30-bookeeper-admin/` e `DESIGN.md`.

# Admin: la pagina, il ponte, il mock e il kit

## Cosa fare

Una nuova app nel workspace, `apps/admin` (`@bookeeper/admin`), costruita come `apps/setup`. Prendi da lì `index.html` (tema scuro prima del primo disegno), `vite.config.ts` (con la configurazione di vitest), `tsconfig.json`, `test-setup.ts`, l'i18n (`shell/i18n.tsx`) e i test di stile e copia.

- **`package.json`:**
  - versione 2.5.0, quella del workspace;
  - gli script di `apps/setup`, con `dev` sulla porta 5176 (`strictPort`);
  - **tutte** le dipendenze dell'app (§13): `@bookeeper/i18n`, `@bookeeper/ui`, `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-opener`, `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`, `qrcode`, `react`, `react-dom`, `react-router` e `zustand` (le versioni di `apps/desktop`);
  - in dev quelle di `apps/setup`, più `@types/qrcode`.
  - Poi `npm install` dalla radice, perché `package-lock.json` conosca il pacchetto.
- **`src/bridge/types.ts`:** il §2, **parola per parola**.
- **`src/bridge/errors.ts`:** `class AdminError extends Error { code: ErrorCode; detail: string | null }` e `asAdminError(e: unknown): AdminError`.
- **`src/bridge/tauri.ts`:** `isTauri()` e `tauriBridge(): Bridge`.
  - Un `invoke` per comando (§3), con gli argomenti in camelCase; un rifiuto `CmdError` diventa `AdminError`.
  - Finestra, plugin e appunti come dice il §3.
  - Gli eventi del §4 con `listen`.
- **`src/bridge/mock.ts`:** `MockData`, `MockScript`, `Scenario`, `emptyMockData()`, `createMockBridge(data, { delayMs })`, `SCENARIOS` (dal `import.meta.glob` della cartella `scenarios/`) e `scenarioFromHash(hash)`.
  - Il mock legge da `MockData`: un campo per ogni lettura; `scripts` per le operazioni; `live` per gli eventi emessi all'iscrizione; `errors` per far rifiutare un metodo.
  - Il mock cambia i suoi dati quando serve: rinominare, aggiungere un invito, togliere un server.
  - Registra le chiamate in `bridge.calls`.
  - Uno scenario che non esiste dà `emptyMockData()` e la rotta `/`.
  - La cartella `scenarios/` resta **vuota**: gli scenari li scrivono gli altri compiti. Basta un `.gitkeep`.
- **`src/bridge/hooks.tsx`:** `BridgeProvider`, `useBridge`, `useServers` (`zustand`), `useLiveOp(id)` e `useAppInfo`, come dice il §13.
- **`src/bridge/shapes.fixture.json`:** per ogni tipo del §2 che passa dal ponte, un array di esempi, con ogni variante delle unioni.
  - I tipi: `AppInfo`, `AppUpdate`, `ServerSummary`, `StatusSnapshot`, `StatusEvent`, `ProgressEvent`, `TechLine`, `CmdError`, `OpOutcome`, `VpsAuth`, `ConnectResult`, `Checks`, `DomainCheck`, `OwnerInvite`, `OwnerForm`, `AdoptFound`, `LibraryRef`, `Person`, `Invite`, `CreatedInvite`, `ReleaseInfo`, `HistoryEntry`, `GoogleKeyInfo`, `GoogleKeySave`, `SourceStat`, `TlsInfo`, `AccessInfo`, `LogLine`.
  - Il compito Rust ne fa un test di andata e ritorno, quindi i campi `null` si scrivono `null`.
- **`src/app/`:**
  - `App.tsx` con `createHashRouter` e le rotte del §13. `/server/:id` va a `/server/:id/overview`; un'area sconosciuta va a `overview`;
  - `useTheme.ts`: sistema, chiaro, scuro; la scelta in `localStorage` dentro `try/catch`; `forcedTheme` del mock vince;
  - `global.css`.
- **`src/main.tsx`:** il ponte vero dentro Tauri, il mock con `#scenario=` fuori.
- **`src/shell/`:**
  - `TitleBar` di 36 px: segno e «Bookeeper Admin» (Lora 15) fuori dalle rotte `/server/…`, «Impostazioni» (icona e testo), i comandi della finestra;
  - `WindowControls`: copia il comportamento di `apps/desktop/src/shell/WindowControls.tsx` e `useMaximized.ts`;
  - `Shell`: titolo e contenuto;
  - `SettingsDialog`: lingua (Sistema, Italiano, English), tema (Sistema, Chiaro, Scuro), canale degli aggiornamenti di Admin (Stabile, Beta), «Cerca aggiornamenti» (`appUpdateCheck`; se c'è, «Installa e riavvia» con `appUpdateInstall`) e la versione.
- **`src/kit/`:** i componenti del §13, ognuno col suo test, e `actions.ts`.
  - `StatusDot` usa i token: `--bk-ok`, `--bk-warn`, `--bk-accent-control` con l'alone `--bk-accent-surface-strong`, e vuoto con l'anello `--bk-border-strong`. Mai il rosso.
  - `StepList` riceve `steps: { id: StepId; label: string; state: 'done' | 'running' | 'pending' | 'failed'; detail?: string; fraction?: number | null }[]`.
  - `TechDetails` riceve `lines: TechLine[]`, mostra le ultime 200 e scorre in fondo da sola.
  - `CopyField` riceve `value`, `label?` e `size?: 'md' | 'lg'` (`lg` per il codice del proprietario).
- **Le viste stub** del §13: ognuna rende un `<section>` con il nome della vista in un titolo, tradotto, e niente altro.
  - `ServerLayout` rende anche `<Outlet />`.
  - I percorsi: `src/list/ServersView.tsx`, `src/list/FirstRun.tsx`, `src/install/InstallWizard.tsx`, `src/install/ConnectWizard.tsx`, `src/server/ServerLayout.tsx`, `src/server/areas/overview/OverviewArea.tsx`, `src/server/areas/updates/UpdatesArea.tsx`, `src/server/areas/people/PeopleArea.tsx`, `src/server/areas/keys/KeysArea.tsx`, `src/server/areas/domain/DomainArea.tsx`, `src/server/areas/access/AccessArea.tsx`, `src/server/areas/logs/LogsArea.tsx`, `src/server/areas/settings/ServerSettingsArea.tsx`.
- **I test d'impalcatura:** `src/adminStyles.test.ts`, `src/adminCopy.test.ts` e `src/adminTranslationKeys.test.ts`, come quelli di `apps/setup` e di `apps/mobile`. La copia controlla tutti i namespace di Admin del §13 che esistono.
- **`admin.json` (it e en),** con:
  - il guscio e le Impostazioni;
  - `errors.<code>` per ogni `ErrorCode`, una frase che dice cosa fare;
  - `status.<headlineKey>`, e `status.working.<opKind>` («Installo Bookeeper», «Aggiorno alla {version}», «Riavvio il server», «Torno alla {version}», «Installo Docker», «Cambio la chiave», «Riavvio Caddy», «Cambio il dominio», «Disinstallo Bookeeper», «Provo la chiave»);
  - `problems.<problemId>.title` e `.text`;
  - `actions.<actionId>`;
  - `steps.<stepId>`;
  - `facts.*`, `google.<state>`, `roles.<role>`;
  - le parole comuni: Copia, Copiata, Riprova, Dettagli tecnici, Annulla, Chiudi, Continua, Indietro.
  - **Le frasi** sono quelle della specifica e degli schizzi:
    - `serverStopped`: «Non risponde da {duration}»;
    - `vpsDown`: «La VPS non risponde da {duration}»;
    - `updateRolledBack`: «Aggiornamento annullato: è tornato alla {from}»;
    - `certExpiring`: «Il certificato scade fra {days} giorni», con il singolare;
    - `diskLow`: «Restano {free} sul disco»;
    - `updateAvailable`: «C’è la versione {version}».

## Test

- `bridge/mock.test.ts`:
  - `scenarioFromHash` sceglie lo scenario, o `emptyMockData`;
  - ogni metodo del ponte esiste nel mock;
  - `scripts` emette gli eventi in ordine e poi risolve con l'esito;
  - `errors` fa rifiutare con `AdminError`;
  - `calls` registra.
- `bridge/tauri.test.ts`: con `invoke` finto, i nomi dei comandi sono quelli del §3 (snake_case), gli argomenti sono in camelCase, e un rifiuto diventa `AdminError`.
- `bridge/shapes.test.ts`: la fixture ha una chiave per ogni tipo elencato sopra, e almeno un esempio per ogni variante di `OpOutcome`, `VpsAuth`, `ConnectResult` e `AddressChoice`.
- `bridge/hooks.test.tsx`:
  - `useServers` carica, aggiorna su `onStatus`, chiama `serverCheck` per ogni server all'avvio;
  - `useLiveOp` segue gli eventi del suo server e ignora gli altri.
- `app/App.test.tsx`: ogni rotta rende la sua vista stub; `/server/x` va a `/server/x/overview`.
- `shell/TitleBar.test.tsx` e `shell/SettingsDialog.test.tsx`.
- Un test per ogni componente del kit. Fra questi, `kit/actions.test.ts`: ogni `ActionId` ha la sua destinazione.

## Acceptance criteria

- `npm test -w @bookeeper/admin`, `npm run typecheck -w @bookeeper/admin` e `npm run build -w @bookeeper/admin` passano.
- `npm test -w @bookeeper/i18n` passa: ogni chiave c'è in it e in en.
- `npm run dev -w @bookeeper/admin` apre una pagina che mostra lo stub di `/`.
- `types.ts` coincide col §2 del contratto.
