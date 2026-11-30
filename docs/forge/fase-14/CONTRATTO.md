# Contratto della fase 14 (versione 2.6.0): Bookeeper Admin

Vale la specifica `docs/superpowers/specs/2026-11-30-bookeeper-admin-design.md`, con gli schizzi in `docs/superpowers/specs/2026-11-30-bookeeper-admin/` (i PNG, e gli HTML con `kit.css`). Il brief della superficie è `apps/admin/.impeccable/surfaces/src-main-tsx.md`. Il contratto della direzione **non** si copia nel codice, nei commenti o nel DOM.

Questo contratto fissa i nomi e le forme che più compiti condividono. Dove tace, decide il compito, dentro la specifica.

## 1. Regole per tutti

- **Ogni compito tocca solo i suoi file** (colonna `files` di `tasks.tsv`). I file «stub» creati dalle impalcature (`admin-ui-scaffold`, `admin-native-scaffold`) appartengono al compito che li riempie: quel compito ne riscrive il corpo, mai la forma pubblica (nomi, parametri, tipi) fissata qui.
- **Test senza rete:** nessun test raggiunge internet, Docker vero, SSH vero o il portachiavi vero. Si usano `FakeHost`, `MemorySecrets`, server HTTP locali su `127.0.0.1` e il server SSH di prova (§6.3).
- **Nomi dei file:** due file della stessa cartella non differiscono solo per le maiuscole (`packages/ui/src/caseCollisions.test.ts`): `ServerCard.tsx` e il suo test `ServerCard.test.tsx`, mai `serverCard.test.tsx`.
- **Dipendenze:** tutte le dipendenze nuove (Rust e npm) le aggiungono le due impalcature, una volta sola. Gli altri compiti non toccano `Cargo.toml`, `Cargo.lock`, `package.json` e `package-lock.json`. Se ne manca una, è un errore del piano.
- **I segreti** (§9) non compaiono mai in: argomenti di un comando, righe dei «Dettagli tecnici», log di Admin (`tracing`), messaggi d'errore, `servers.json`, eventi, la pagina (tranne codice di setup e codici d'invito mentre si mostrano).
- **Il rosso** solo nelle conferme (`Dialog tone="danger"`, `ConfirmDialog`) e nella `DangerZone` delle Impostazioni del server. Errori e guasti sono ambra (`--bk-warn`), come vuole `DESIGN.md` («Zona pericolosa»).
- **Copia:** italiano e inglese; apostrofi tipografici (’) nei JSON; frasi corte; i testi sono quelli della specifica e degli schizzi.
- **Rust:** `cargo fmt`, `cargo clippy --all-targets -- -D warnings`. Niente `unwrap()` fuori dai test. Niente OpenSSL, niente `aws-lc`: `cargo tree -i aws-lc-sys` e `cargo tree -i openssl-sys` non stampano niente.
- **Commit:** soggetto all'imperativo, in inglese, come nel resto del repository.

## 2. Il ponte: `apps/admin/src/bridge/types.ts`

`admin-ui-scaffold` scrive questo file **com'è**. Il lato Rust ha gli stessi nomi in `serde(rename_all = "camelCase")`; le unioni con `kind`/`state`/`ok` sono enum `serde(tag = ...)`; le stringhe letterali sono enum con `rename_all` adatto (camelCase, o snake_case per `ErrorCode` e `KeyStatus`).

```ts
// Tipi del ponte fra la pagina e il lato nativo, fissati da docs/forge/fase-14/CONTRATTO.md (JSON in camelCase).
export type ServerId = string;
export type Place = 'local' | 'vps';
export type Channel = 'stable' | 'beta';
export type Tone = 'ok' | 'warn' | 'work' | 'unknown';
export type Role = 'owner' | 'admin' | 'member' | 'guest';
export type InviteRole = 'admin' | 'member' | 'guest';

export interface AppInfo {
  version: string;
  platform: 'windows' | 'macos' | 'linux';
  computerName: string;
  keychain: 'ok' | 'unavailable';
}

export interface AppUpdate {
  version: string;
  notes: string;
}

export interface Vps {
  host: string;
  port: number;
  user: string;
}

export type AddressChoice =
  | { kind: 'caddy'; domain: string; email: string | null }
  | { kind: 'external'; publicUrl: string }
  | { kind: 'home'; lanIp: string; port: number };

export type InstallStep = 'where' | 'access' | 'checks' | 'address' | 'install' | 'invite' | 'sources' | 'done';

export interface InstallProgress {
  /** Il passo in cui si è. */
  step: InstallStep;
  done: InstallStep[];
  updatedAt: string;
}

export interface ApiAccount {
  displayName: string;
  role: Role;
  libraryName: string;
}

export type JournalKind =
  | 'installed'
  | 'adopted'
  | 'updated'
  | 'rolledBack'
  | 'restarted'
  | 'inviteCreated'
  | 'inviteRevoked'
  | 'keySaved'
  | 'keyRemoved'
  | 'sshKeyRotated'
  | 'domainChanged';

export interface JournalEntry {
  at: string;
  kind: JournalKind;
  params: Record<string, string | number>;
}

export interface ServerSummary {
  id: ServerId;
  name: string;
  place: Place;
  vps: Vps | null;
  origin: 'installed' | 'adopted';
  address: AddressChoice | null;
  /** L'indirizzo per le app; null finché non c'è. */
  publicUrl: string | null;
  channel: Channel;
  /** Non null: installazione a metà. */
  install: InstallProgress | null;
  /** L'ultimo controllo salvato. */
  status: StatusSnapshot | null;
  account: ApiAccount | null;
  /** Le ultime 5 azioni, dalla più recente. */
  journal: JournalEntry[];
}

export type HeadlineKey =
  | 'checking'
  | 'working'
  | 'installHalf'
  | 'rollbackFailed'
  | 'vpsDown'
  | 'serverStopped'
  | 'dockerOff'
  | 'keyRefused'
  | 'hostKeyChanged'
  | 'updateRolledBack'
  | 'certExpiring'
  | 'googleInvalid'
  | 'diskLow'
  | 'googleQuota'
  | 'updateAvailable'
  | 'allGood';

export type ProblemId =
  | 'installHalf'
  | 'rollbackFailed'
  | 'vpsDown'
  | 'serverStopped'
  | 'dockerOff'
  | 'keyRefused'
  | 'hostKeyChanged'
  | 'updateRolledBack'
  | 'certExpiring'
  | 'googleInvalid'
  | 'diskLow'
  | 'googleQuota';

export type ActionId =
  | 'resume'
  | 'retryRollback'
  | 'recheck'
  | 'restartServer'
  | 'startDocker'
  | 'reenterPassword'
  | 'openAccess'
  | 'retryUpdate'
  | 'retryRenewal'
  | 'seeWhy'
  | 'changeGoogleKey'
  | 'update';

export interface Problem {
  id: ProblemId;
  params: Record<string, string | number>;
  action: ActionId | null;
}

export type GoogleState = 'active' | 'invalid' | 'quota' | 'none' | 'unknown';

export interface Facts {
  version: string | null;
  /** In casa: "192.168.1.20:7842". */
  address: string | null;
  /** ISO: scadenza del certificato pubblico. */
  httpsUntil: string | null;
  diskFreeBytes: number | null;
  diskTotalBytes: number | null;
  google: GoogleState;
  /** ISO: avvio del container del server. */
  runningSince: string | null;
  people: number | null;
  pendingInvites: number | null;
  /** null in casa. */
  ssh: 'thisKey' | 'refused' | null;
  /** ISO: l'ultima risposta del server. */
  lastAnswer: string | null;
}

export interface StatusSnapshot {
  checkedAt: string;
  tone: Tone;
  headline: { key: HeadlineKey; params: Record<string, string | number> };
  problems: Problem[];
  facts: Facts;
  update: { version: string } | null;
}

export interface StatusEvent {
  serverId: ServerId;
  status: StatusSnapshot;
}

export type OpKind =
  | 'install'
  | 'docker'
  | 'update'
  | 'rollback'
  | 'restart'
  | 'rotateKey'
  | 'caddy'
  | 'domain'
  | 'uninstall'
  | 'googleKey';

export type StepId =
  | 'prepare'
  | 'download'
  | 'verify'
  | 'load'
  | 'start'
  | 'certificate'
  | 'health'
  | 'dockerRepo'
  | 'dockerPackages'
  | 'dockerService'
  | 'snapshot'
  | 'switch'
  | 'stop'
  | 'restore'
  | 'restart'
  | 'generate'
  | 'addKey'
  | 'testKey'
  | 'removeKey'
  | 'write'
  | 'remove'
  | 'deleteData';

export interface ProgressEvent {
  serverId: ServerId;
  op: OpKind;
  step: StepId;
  state: 'running' | 'done' | 'failed';
  /** 0..1, solo per i passi che lo sanno. */
  fraction: number | null;
  bytes: { done: number; total: number } | null;
}

export interface TechLine {
  serverId: ServerId;
  op: OpKind;
  kind: 'cmd' | 'out' | 'ok' | 'err';
  text: string;
}

export type ErrorCode =
  | 'keychain_unavailable'
  | 'not_found'
  | 'busy'
  | 'invalid_input'
  | 'ssh_unreachable'
  | 'ssh_auth_refused'
  | 'ssh_host_key_unknown'
  | 'ssh_host_key_changed'
  | 'ssh_key_file_invalid'
  | 'ssh_key_passphrase'
  | 'not_root'
  | 'unsupported_os'
  | 'unsupported_arch'
  | 'docker_missing'
  | 'docker_off'
  | 'compose_missing'
  | 'port_busy'
  | 'disk_low'
  | 'dns_mismatch'
  | 'release_unavailable'
  | 'signature_invalid'
  | 'update_older'
  | 'download_failed'
  | 'checksum_mismatch'
  | 'image_load_failed'
  | 'start_failed'
  | 'certificate_timeout'
  | 'health_timeout'
  | 'command_failed'
  | 'not_admin_managed'
  | 'api_unreachable'
  | 'api_auth'
  | 'api_forbidden'
  | 'api_session_expired'
  | 'setup_closed'
  | 'setup_code_invalid'
  | 'rate_limited'
  | 'google_unreachable'
  | 'io'
  | 'not_ready';

/** Come i comandi rifiutano: `tauri.ts` lo trasforma in `AdminError`. */
export interface CmdError {
  code: ErrorCode;
  /** Testo tecnico già ripulito dai segreti, per «Dettagli tecnici»; mai mostrato da solo. */
  detail: string | null;
}

export type OpOutcome =
  | { ok: true }
  | { ok: false; error: ErrorCode; step: StepId | null; rolledBack: boolean; detail: string | null };

export type VpsAuth =
  | { kind: 'password'; password: string }
  | { kind: 'thisKey' }
  | { kind: 'keyFile'; path: string; passphrase: string | null };

export type ConnectResult = { state: 'ok' } | { state: 'hostKey'; fingerprint: string };

export type CheckId =
  | 'system'
  | 'arch'
  | 'root'
  | 'docker'
  | 'compose'
  | 'port'
  | 'ports'
  | 'disk'
  | 'sharing'
  | 'existing';

export type CheckFix = 'installDocker' | 'downloadDocker' | 'useExternal' | 'changePort' | 'adopt';

export interface CheckItem {
  id: CheckId;
  state: 'ok' | 'problem' | 'unknown';
  params: Record<string, string | number>;
  fix: CheckFix | null;
}

export interface Checks {
  place: Place;
  items: CheckItem[];
  /** "Ubuntu 24.04", "Windows 11". */
  os: string | null;
  arch: 'amd64' | 'arm64' | null;
  canInstallDocker: boolean;
}

export interface DomainCheck {
  domain: string;
  addresses: string[];
  pointsHere: boolean;
  port80: 'free' | 'busy';
  port443: 'free' | 'busy';
  busyBy: string | null;
}

export interface OwnerInvite {
  /** https://<indirizzo>/#/setup?code=XXXX-XXXX-XXXX */
  url: string;
  code: string;
}

export interface OwnerForm {
  libraryName: string;
  displayName: string;
  email: string;
  password: string;
}

export interface AdoptFound {
  dir: string;
  service: string;
  imageRef: string;
  version: string | null;
  proxy: 'external' | 'selfTls' | 'none';
  publicUrl: string | null;
  googleKeyFromEnv: boolean;
}

export interface LibraryRef {
  id: string;
  name: string;
}

export interface Person {
  id: string;
  displayName: string;
  role: Role;
  isMe: boolean;
  email: string | null;
  devices: number;
  lastSeen: string | null;
}

export interface Invite {
  id: string;
  role: Role;
  createdBy: string;
  createdAt: string;
  expiresAt: string;
}

export interface CreatedInvite {
  /** https://<indirizzo>/#/pair?code=… */
  link: string;
  code: string;
  role: InviteRole;
  expiresAt: string;
}

export interface ReleaseInfo {
  current: string | null;
  latest: { version: string; pubDate: string; notes: string } | null;
  channel: Channel;
}

export interface HistoryEntry {
  at: string;
  from: string | null;
  to: string;
  result: 'ok' | 'rolledBack' | 'failed' | 'external';
  seconds: number | null;
}

export type KeyStatus = 'ok' | 'invalid_key' | 'quota' | 'unreachable' | 'not_configured';

export interface GoogleKeyInfo {
  status: GoogleState;
  last4: string | null;
  /** false: il compose non legge la chiave da .env, e Admin non la cambia. */
  editable: boolean;
}

export interface GoogleKeySave {
  status: KeyStatus;
  saved: boolean;
}

export interface SourceStat {
  id: string;
  configured: boolean;
  calls: number;
  found: number;
  failed: number;
  avgMs: number | null;
  pausedUntil: string | null;
}

export interface TlsInfo {
  kind: 'webpki' | 'self' | 'none';
  domain: string | null;
  issuer: string | null;
  notAfter: string | null;
  /** SHA-256 in esadecimale con i due punti. */
  fingerprint: string | null;
  /** La frase di verifica, solo per 'self'. */
  phrase: string | null;
  managedBy: 'admin' | 'external' | 'server';
  email: string | null;
  lastRenewalError: string | null;
}

export interface AccessInfo {
  vps: Vps | null;
  keyFingerprint: string | null;
  keyAlgo: 'ed25519' | 'rsa' | 'ecdsa' | null;
  hostKey: { fingerprint: string; seenAt: string } | null;
  refused: boolean;
  account: ApiAccount | null;
}

export interface LogLine {
  at: string | null;
  service: 'server' | 'caddy';
  level: 'info' | 'warn' | 'error';
  text: string;
}

export type Unlisten = () => void;

/** Tutto quello che la pagina chiede al lato nativo. I componenti lo usano solo dagli hook. */
export interface Bridge {
  /** Lo scenario `dark` del mock; l'app vera segue sistema e Impostazioni. */
  readonly forcedTheme?: 'dark';
  // L'app e la finestra
  appInfo(): Promise<AppInfo>;
  appUpdateCheck(channel: Channel): Promise<AppUpdate | null>;
  appUpdateInstall(): Promise<void>;
  openExternal(url: string): Promise<void>;
  pickKeyFile(): Promise<string | null>;
  pickSavePath(defaultName: string): Promise<string | null>;
  copyText(text: string): Promise<void>;
  minimize(): Promise<void>;
  toggleMaximize(): Promise<void>;
  close(): Promise<void>;
  isMaximized(): Promise<boolean>;
  onResized(handler: () => void): Promise<Unlisten>;
  // I server
  serversList(): Promise<ServerSummary[]>;
  serverCheck(id: ServerId): Promise<StatusSnapshot>;
  serverRename(id: ServerId, name: string): Promise<void>;
  serverSetChannel(id: ServerId, channel: Channel): Promise<void>;
  serverForget(id: ServerId): Promise<void>;
  serverUninstall(id: ServerId, deleteData: boolean): Promise<OpOutcome>;
  serverRestart(id: ServerId): Promise<OpOutcome>;
  dockerStart(): Promise<void>;
  localAddresses(): Promise<string[]>;
  // Aggiungere un server
  installStart(place: Place, name: string, vps: Vps | null): Promise<ServerId>;
  sshPublicKey(id: ServerId): Promise<string>;
  vpsConnect(id: ServerId, auth: VpsAuth): Promise<ConnectResult>;
  vpsTrustHostKey(id: ServerId, fingerprint: string): Promise<void>;
  installChecks(id: ServerId): Promise<Checks>;
  installDocker(id: ServerId): Promise<OpOutcome>;
  checkDomain(id: ServerId, domain: string): Promise<DomainCheck>;
  installSetAddress(id: ServerId, address: AddressChoice): Promise<void>;
  installRun(id: ServerId): Promise<OpOutcome>;
  ownerInvite(id: ServerId, reissue: boolean): Promise<OwnerInvite>;
  installFinish(id: ServerId): Promise<void>;
  installAbandon(id: ServerId): Promise<void>;
  adoptScan(id: ServerId): Promise<AdoptFound | null>;
  adoptConfirm(id: ServerId): Promise<void>;
  // L'account dell'API
  createOwner(id: ServerId, form: OwnerForm): Promise<ApiAccount>;
  apiLibraries(id: ServerId, email: string, password: string): Promise<LibraryRef[]>;
  apiLogin(id: ServerId, email: string, password: string, libraryId: string | null): Promise<ApiAccount>;
  apiPair(id: ServerId, code: string): Promise<ApiAccount>;
  apiLogout(id: ServerId): Promise<void>;
  // Persone e inviti
  peopleList(id: ServerId): Promise<Person[]>;
  invitesList(id: ServerId): Promise<Invite[]>;
  inviteCreate(id: ServerId, role: InviteRole, expiresInDays: number): Promise<CreatedInvite>;
  inviteRevoke(id: ServerId, inviteId: string): Promise<void>;
  personSetRole(id: ServerId, userId: string, role: InviteRole): Promise<void>;
  personRemove(id: ServerId, userId: string): Promise<void>;
  personMakeOwner(id: ServerId, userId: string): Promise<void>;
  // Aggiornamenti
  releaseInfo(id: ServerId): Promise<ReleaseInfo>;
  updateRun(id: ServerId, version: string): Promise<OpOutcome>;
  rollbackRetry(id: ServerId): Promise<OpOutcome>;
  updateHistory(id: ServerId): Promise<HistoryEntry[]>;
  // Chiavi delle fonti
  googleKeyInfo(id: ServerId): Promise<GoogleKeyInfo>;
  googleKeySave(id: ServerId, key: string, force: boolean): Promise<GoogleKeySave>;
  googleKeyRemove(id: ServerId): Promise<void>;
  sourceStats(id: ServerId): Promise<SourceStat[] | null>;
  // Dominio e HTTPS
  tlsInfo(id: ServerId): Promise<TlsInfo>;
  caddyRestart(id: ServerId): Promise<OpOutcome>;
  domainChange(id: ServerId, domain: string, email: string | null): Promise<OpOutcome>;
  // Accesso
  accessInfo(id: ServerId): Promise<AccessInfo>;
  sshRotateKey(id: ServerId): Promise<OpOutcome>;
  sshReinstallKey(id: ServerId, password: string): Promise<OpOutcome>;
  sshUseKeyFile(id: ServerId, path: string, passphrase: string | null): Promise<void>;
  // Log
  logsFetch(id: ServerId): Promise<LogLine[]>;
  logsSave(id: ServerId, path: string): Promise<void>;
  // Eventi
  onProgress(handler: (event: ProgressEvent) => void): Promise<Unlisten>;
  onTech(handler: (line: TechLine) => void): Promise<Unlisten>;
  onStatus(handler: (event: StatusEvent) => void): Promise<Unlisten>;
}
```

## 3. I comandi Tauri

Un comando per ogni metodo del ponte che non è della finestra o di un plugin. Il nome Rust è il nome del metodo in snake_case: `serversList` → `servers_list`, `apiLogin` → `api_login`. Gli argomenti hanno gli stessi nomi, in snake_case (`libraryId` → `library_id`, `deleteData` → `delete_data`). Tauri 2 converte i nomi da solo.

- **Restituiscono `Result<T, CmdError>`.** `CmdError` si serializza come `{ code, detail }`.
- **Un comando che lancia un'operazione lunga** emette gli eventi del §4. Ritorna l'`OpOutcome` alla fine, senza rifiutare.
- **Un'operazione per server alla volta:** la seconda risponde subito con `busy`.

**Plugin, non comandi:**
- `openExternal`: `@tauri-apps/plugin-opener`;
- `pickKeyFile` e `pickSavePath`: `@tauri-apps/plugin-dialog`;
- `copyText`: `navigator.clipboard.writeText`;
- i metodi della finestra: `@tauri-apps/api/window`.

**Chi scrive quale comando:**

| Compito | Comandi |
|---|---|
| `admin-native-scaffold` | `app_info`, `servers_list`, `server_rename`, `server_set_channel`, `server_forget`, `local_addresses`, `install_start`, `install_finish`, `install_abandon`; tutti gli altri come stub che rispondono `not_ready` |
| `admin-core-release` | `app_update_check`, `app_update_install` |
| `admin-core-ssh` | `ssh_public_key`, `vps_connect`, `vps_trust_host_key`, `access_info`, `ssh_rotate_key`, `ssh_reinstall_key`, `ssh_use_key_file` |
| `admin-core-api` | `create_owner`, `api_libraries`, `api_login`, `api_pair`, `api_logout`, `people_list`, `invites_list`, `invite_create`, `invite_revoke`, `person_set_role`, `person_remove`, `person_make_owner`, `source_stats` |
| `admin-core-install` | `install_checks`, `install_docker`, `check_domain`, `install_set_address`, `install_run`, `owner_invite`, `adopt_scan`, `adopt_confirm` |
| `admin-core-update` | `release_info`, `update_run`, `rollback_retry`, `update_history` |
| `admin-core-probe` | `server_check`, `tls_info`, `logs_fetch`, `logs_save` |
| `admin-core-ops` | `server_uninstall`, `server_restart`, `docker_start`, `google_key_info`, `google_key_save`, `google_key_remove`, `caddy_restart`, `domain_change` |

**Dove vivono:** i comandi stanno in `apps/admin/src-tauri/src/cmd/<area>.rs`, un file per riga della tabella:
- `app.rs`, `servers.rs`, `release.rs`, `ssh.rs`, `account.rs`, `install.rs`, `update.rs`, `probe.rs`, `ops.rs`;
- li registra `lib.rs`, una volta per tutte, in `admin-native-scaffold`.

## 4. Gli eventi

- **`admin://progress`:** `ProgressEvent`.
  - Un passo emette `running` all'inizio, e `done` o `failed` alla fine.
  - `download` emette `running` con `fraction` e `bytes` al massimo 4 volte al secondo.
- **`admin://tech`:** `TechLine`, le righe dei «Dettagli tecnici».
  - `cmd`: il comando come lo mostra `Cmd::display()`;
  - `out`: l'uscita, già ripulita da `redact`, al massimo 40 righe per comando;
  - `ok` o `err`: l'esito.
- **`admin://status`:** `StatusEvent`, dopo ogni `server_check` e alla fine di ogni operazione.

**Nel nucleo:** gli eventi passano per il tratto `Sink` (§6.1). `src-tauri` lo realizza con `AppHandle::emit`.

## 5. Gli errori

`AdminError` (nucleo) ha un `code() -> ErrorCode` e un `detail() -> Option<String>`.

**Cosa vuol dire ogni codice:**

| Codice | Quando |
|---|---|
| `ssh_unreachable` | connessione TCP rifiutata o oltre 10 s |
| `ssh_auth_refused` | il server SSH rifiuta chiave o password |
| `ssh_host_key_unknown` | prima volta; `detail` è l'impronta `SHA256:…` |
| `ssh_host_key_changed` | l'impronta non è quella salvata |
| `not_root` | né root né `sudo -n true` |
| `docker_missing` | il comando `docker` non c'è (127, o non trovato) |
| `docker_off` | `Cannot connect to the Docker daemon` |
| `compose_missing` | `docker compose version` fallisce |
| `port_busy` | porta occupata; `detail` è porta e processo |
| `release_unavailable` | puntatore o manifest non leggibili |
| `signature_invalid` | firma assente o sbagliata |
| `update_older` | la versione chiesta non è più nuova di quella che gira |
| `command_failed` | uscita diversa da zero; `detail`: le ultime 20 righe di stderr, ripulite |
| `not_admin_managed` | l'operazione richiede la cartella con il segno di Admin |
| `api_auth` | 401 al login |
| `api_forbidden` | 403 |
| `api_session_expired` | il rinnovo del token è fallito: serve accedere di nuovo |
| `rate_limited` | 429 |
| `setup_closed` | la libreria c'è già |
| `setup_code_invalid` | 403 `setup_code_invalid` |
| `not_ready` | uno stub non ancora riempito |

I codici che il nome spiega da solo non sono in tabella.

## 6. Il nucleo: `crates/bookeeper-admin-core`

`admin-native-scaffold` crea il crate, lo aggiunge a `members` nel `Cargo.toml` della radice, e scrive `lib.rs` con tutti i moduli:

```rust
pub mod adopt; pub mod api; pub mod docker; pub mod error; pub mod host; pub mod install;
pub mod keys; pub mod logs; pub mod model; pub mod net; pub mod probe; pub mod progress; pub mod quote;
pub mod redact; pub mod release; pub mod secrets; pub mod ssh; pub mod status; pub mod store;
pub mod templates; pub mod tls; pub mod update;
```

**I moduli degli altri compiti** nascono come file con la sola riga `//!` che ne dice lo scopo. Il compito che li possiede li riempie.

| Modulo | Compito |
|---|---|
| `error`, `model`, `host`, `net` (il tratto e `FakeNet`), `progress`, `quote`, `secrets`, `store`; `release` con la sola costante `BASE` | `admin-native-scaffold` |
| `release`, `status`, `redact`, `tls` | `admin-core-release` |
| `ssh` | `admin-core-ssh` |
| `api` | `admin-core-api` |
| `docker`, `templates`, `install`, `adopt`; `RealNet` in `net` | `admin-core-install` |
| `update` | `admin-core-update` |
| `probe`, `logs` | `admin-core-probe` |
| `keys` | `admin-core-ops` |

**Dipendenze del crate:**
- per il nucleo: `serde`, `serde_json`, `thiserror`, `tokio`, `reqwest 0.12` (default-features off, `rustls-tls`, `json`, `stream`), `keyring 3` (le stesse feature dell'app per computer), `async-trait`, `time`, `semver`, `rand`, `zeroize`, `sha2`, `hex`, `base64`, `url`, `tracing`;
- i compiti aggiungono le loro: `russh 0.65` (`default-features = false`, feature `ring`, `flate2`, `rsa`), `minisign-verify`, `x509-parser`, `tokio-rustls`, `rustls 0.23`, `if-addrs`, `sysinfo`, `bookeeper-net` (path);
- in dev: `tempfile`, `minisign`, `rcgen 0.13` (`pem`, `ring`), `tokio` con `macros` e `rt-multi-thread`; `bookeeper-core` e `bookeeper-server` (path) nei test dell'API.
- `minisign-verify` 0.3, `x509-parser` 0.18, `tokio-rustls` 0.26, `rustls` 0.23 (feature `ring`) e `webpki-roots` 1 sono già nel `Cargo.lock`: si usano quelle versioni.

### 6.1 Fondamenta (`admin-native-scaffold`)

```rust
// error.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)] #[serde(rename_all = "snake_case")]
pub enum ErrorCode { /* i codici del §2, nello stesso ordine */ }
#[derive(Debug, thiserror::Error)]
pub enum AdminError { /* una variante per codice; quelle col dettaglio portano String */ }
impl AdminError { pub fn code(&self) -> ErrorCode; pub fn detail(&self) -> Option<String>;
                  pub fn new(code: ErrorCode, detail: Option<String>) -> Self; }

// model.rs — i tipi del §2 (tutti quelli che passano dal ponte), più quelli salvati:
pub struct ServerRecord {
    pub id: ServerId, pub name: String, pub place: Place, pub vps: Option<Vps>, pub origin: Origin,
    pub address: Option<AddressChoice>, pub public_url: Option<String>, pub channel: Channel,
    pub install: Option<InstallProgress>, pub layout: Option<Layout>,
    pub host_key: Option<HostKey>,            // { fingerprint, seen_at }
    pub ssh_key: Option<SshKeyInfo>,          // { fingerprint, algo, public_line }
    pub tls_pin: Option<String>,              // impronta esadecimale del certificato di casa
    pub account: Option<ApiAccount>, pub account_meta: Option<AccountMeta>, // { library_id, user_id, device_id }
    pub status: Option<StatusSnapshot>, pub operation: Option<OperationJournal>,
    pub history: Vec<HistoryEntry>,           // al massimo 20
    pub journal: Vec<JournalEntry>,           // al massimo 30
    pub google: Option<GoogleCache>,          // { state: GoogleState, checked_at }
    pub created_at: String,
}
pub struct Layout {
    pub dir: String, pub compose_file: String, pub project: String, pub service: String,
    pub image_ref: String, pub caddy_service: Option<String>, pub env_file: Option<String>,
    pub sudo: bool, pub marker: bool,
}
pub struct OperationJournal { pub op: OpKind, pub step: StepId, pub from: Option<String>, pub to: Option<String>, pub started_at: String }
impl ServerRecord { pub fn summary(&self) -> ServerSummary; }   // journal: le ultime 5
pub fn new_server_id() -> ServerId;    // 12 caratteri [a-z0-9], casuali
pub fn short_id(id: &ServerId) -> &str; // i primi 6

// host.rs
pub enum HostKind { Local, Ssh }
pub struct Cmd { pub program: String, pub args: Vec<String>, pub stdin: Option<zeroize::Zeroizing<Vec<u8>>>,
                 pub sudo: bool, pub cwd: Option<String>, pub timeout: std::time::Duration }
impl Cmd { pub fn new(program: &str) -> Self;             // timeout 120 s
           pub fn arg(self, a: impl Into<String>) -> Self; pub fn args(self, a: &[&str]) -> Self;
           pub fn stdin(self, bytes: Vec<u8>) -> Self; pub fn sudo(self, on: bool) -> Self;
           pub fn timeout(self, d: Duration) -> Self;
           /// Quello che vede «Dettagli tecnici»: `sudo` incluso, argomenti quotati con quote::sh. Mai stdin.
           pub fn display(&self) -> String; }
pub struct Output { pub status: i32, pub stdout: String, pub stderr: String }
#[async_trait] pub trait Host: Send + Sync {
    fn kind(&self) -> HostKind;
    async fn run(&self, cmd: &Cmd) -> Result<Output, AdminError>;
    /// Come `run`, chiamando `on_err` per ogni pezzo di stderr man mano (curl e il suo avanzamento).
    async fn run_streaming(&self, cmd: &Cmd, on_err: &(dyn Fn(&str) + Send + Sync)) -> Result<Output, AdminError>;
    async fn write_file(&self, path: &str, bytes: &[u8], mode: u32) -> Result<(), AdminError>;
    async fn read_file(&self, path: &str) -> Result<Option<Vec<u8>>, AdminError>;
}
pub struct LocalHost;   // std/tokio process; su Windows CREATE_NO_WINDOW (0x0800_0000); cerca `docker`
                        // anche in C:\Program Files\Docker\Docker\resources\bin, /usr/local/bin,
                        // /opt/homebrew/bin, /Applications/Docker.app/Contents/Resources/bin
pub struct FakeHost;    // sempre compilato (lo usano i test di altri crate e moduli)
impl FakeHost { pub fn new(kind: HostKind) -> Self;
    /// Il primo `on` il cui prefisso combacia con `cmd.display()` risponde; più risposte allo stesso
    /// prefisso si consumano in ordine e l'ultima resta. Senza risposta: Output { status: 127, .. }.
    pub fn on(&self, prefix: &str, out: Output) -> &Self;
    pub fn ok(&self, prefix: &str, stdout: &str) -> &Self;          // status 0
    pub fn fail(&self, prefix: &str, status: i32, stderr: &str) -> &Self;
    pub fn commands(&self) -> Vec<String>;                            // i display() in ordine
    pub fn file(&self, path: &str) -> Option<(Vec<u8>, u32)>;         // contenuto e permessi scritti
    pub fn put_file(&self, path: &str, bytes: &[u8]); }

// model.rs, anche:
pub struct CertInfo { pub not_after: String, pub issuer: String, pub sha256: String, pub webpki_valid: bool }

// net.rs — tutto quello che va in rete da Admin, dietro un tratto, perché i test non escano
#[async_trait] pub trait Net: Send + Sync {
    async fn resolve(&self, domain: &str) -> Result<Vec<std::net::IpAddr>, AdminError>;
    async fn cert(&self, host: &str, port: u16) -> Result<CertInfo, AdminError>;
    async fn health(&self, base_url: &str, pin: Option<[u8; 32]>) -> Result<String /* version */, AdminError>;
    async fn setup_status(&self, base_url: &str, pin: Option<[u8; 32]>) -> Result<bool /* needs_setup */, AdminError>;
    async fn get_bytes(&self, url: &str) -> Result<Vec<u8>, AdminError>;
    async fn download(&self, url: &str, dest: &std::path::Path, on_progress: &(dyn Fn(u64, u64) + Send + Sync)) -> Result<(), AdminError>;
}
pub struct FakeNet;   // con risposte preparate: FakeNet::new().resolve_to(..).cert_for(..).health_seq(..).bytes(url, ..)
// `RealNet` (in questo file) la scrive `admin-core-install`: reqwest, tls::probe, tokio::net::lookup_host.

// progress.rs
pub trait Sink: Send + Sync { fn progress(&self, e: ProgressEvent); fn tech(&self, l: TechLine); }
pub struct NullSink; pub struct VecSink { /* Mutex<Vec<..>> */ }  // VecSink::progress_events(), tech_lines()
/// Esegue `cmd` su `host` emettendo `cmd`, `out` (ripulito con redact::redact) e `ok`/`err`.
pub async fn run_logged(host: &dyn Host, sink: &dyn Sink, id: &ServerId, op: OpKind, cmd: &Cmd) -> Result<Output, AdminError>;

// quote.rs
pub fn sh(arg: &str) -> String;   // POSIX: senza apici se [A-Za-z0-9_./:@%+=,-]+, altrimenti '...' con ' → '\''

// secrets.rs
pub trait Secrets: Send + Sync {
    fn get(&self, account: &str) -> Result<Option<zeroize::Zeroizing<String>>, AdminError>;
    fn set(&self, account: &str, value: &str) -> Result<(), AdminError>;
    fn delete(&self, account: &str) -> Result<(), AdminError>;   // assente = Ok
}
pub const SERVICE: &str = "org.bookeeper.admin";
pub struct KeyringSecrets; pub struct MemorySecrets;
pub enum SecretKind { SshKey, Access, Refresh, SetupCode, GoogleKey }
pub fn account(id: &ServerId, kind: SecretKind) -> String;   // "<id>/ssh-key" | access | refresh | setup-code | google-key
pub fn forget_all(s: &dyn Secrets, id: &ServerId) -> Result<(), AdminError>;
pub fn probe(s: &dyn Secrets) -> bool;   // scrive, legge e cancella "probe/check"

// store.rs — `servers.json` nella cartella dati; scrittura atomica (file temporaneo + rename)
pub struct Store;
impl Store { pub fn open(dir: &Path) -> Result<Store, AdminError>;
    pub fn list(&self) -> Vec<ServerRecord>; pub fn get(&self, id: &ServerId) -> Option<ServerRecord>;
    pub fn insert(&self, r: ServerRecord) -> Result<(), AdminError>;
    pub fn update<F: FnOnce(&mut ServerRecord)>(&self, id: &ServerId, f: F) -> Result<ServerRecord, AdminError>;
    pub fn remove(&self, id: &ServerId) -> Result<(), AdminError>;
    pub fn journal(&self, id: &ServerId, kind: JournalKind, params: Vec<(&str, String)>) -> Result<(), AdminError>; }
```

### 6.2 Rilascio, stato, pulizia, certificati (`admin-core-release`)

```rust
// release.rs
pub const BASE: &str = "https://updates.neokeeper.dev/v2";
pub struct ImageFile { pub file: String, pub size: u64, pub sha256: String }
pub struct Manifest { pub version: String, pub pub_date: String, pub notes: String,
                      pub caddy_image: String, pub images: BTreeMap<String, ImageFile> } // "linux-amd64", "linux-arm64"
/// `<base>/server/<channel>.json` → manifest + `.sig` → firma verificata → Manifest.
pub async fn fetch_latest(net: &dyn Net, base: &str, channel: Channel, pubkey: Option<&str>) -> Result<Manifest, AdminError>;
/// La firma alla maniera di Tauri: `pubkey` e `sig` sono base64 dei testi minisign.
pub fn verify(pubkey_b64: &str, sig_b64: &str, data: &[u8]) -> Result<(), AdminError>;
pub fn image_url(base: &str, version: &str, file: &str) -> String;   // <base>/server/<v>/<file>
pub fn arch_key(arch: &str) -> Option<&'static str>;                // x86_64|amd64 → linux-amd64, aarch64|arm64 → linux-arm64
pub fn is_newer(candidate: &str, current: &str) -> bool;           // semver; una beta non è più nuova sul canale stabile

// status.rs — funzione pura (§10)
pub struct Probe { /* §10 */ }
pub fn compute(p: &Probe) -> StatusSnapshot;

// redact.rs
/// Toglie: codici di setup (XXXX-XXXX-XXXX nell'alfabeto ABCDEFGHJKMNPQRSTUVWXYZ23456789) → «‹codice›»;
/// `key=…` nelle query → `key=‹segreto›`; `Authorization: …` e `Bearer …` → `‹segreto›`; ogni stringa di `extra`.
pub fn redact(text: &str, extra: &[&str]) -> String;

// tls.rs (CertInfo sta in model.rs)
pub async fn probe(host: &str, port: u16, timeout: Duration) -> Result<CertInfo, AdminError>;
```

`app_update_check` e `app_update_install` copiano `apps/desktop/src-tauri/src/updates.rs`:
- il manifest è `<base>/admin/<canale>/latest.json`;
- la chiave pubblica viene da `option_env!("BOOKEEPER_UPDATER_PUBKEY")`;
- senza chiave, il controllo risponde `null`.

### 6.3 SSH (`admin-core-ssh`)

```rust
pub struct SshTarget { pub host: String, pub port: u16, pub user: String }
pub enum SshAuth { Password(zeroize::Zeroizing<String>), Key(zeroize::Zeroizing<String> /* OpenSSH privata */) }
pub struct SshHost;   // impl Host; stdin per le scritture (`sh -c 'umask 077; cat > "$1"' sh <path>` + chmod)
pub async fn connect(t: &SshTarget, auth: SshAuth, known: Option<&str /* SHA256:… */>, sudo: bool) -> Result<SshHost, AdminError>;
pub struct KeyPair { pub private_openssh: zeroize::Zeroizing<String>, pub public_line: String, pub fingerprint: String, pub algo: String }
pub fn generate(comment: &str) -> Result<KeyPair, AdminError>;   // ed25519
pub fn load_private(text: &str, passphrase: Option<&str>) -> Result<KeyPair, AdminError>;  // OpenSSH; cifrata → passphrase
pub async fn install_public_key(host: &dyn Host, public_line: &str) -> Result<(), AdminError>;  // ~/.ssh 700, authorized_keys 600, senza doppioni
pub async fn remove_public_key(host: &dyn Host, public_line: &str) -> Result<(), AdminError>;
/// Il server SSH di prova, in processo (russh::server): password e chiave, esegue i comandi con una tabella.
pub mod testing { pub struct TestServer; /* start(), port(), host_key_fingerprint(), set_password(), authorized(), executed() */ }
```

**In `src-tauri/src/hosts.rs`** (che `admin-native-scaffold` crea con il solo ramo locale), `HostPool::get(state, id)`:
- tiene una connessione per server;
- la chiave viene dal portachiavi, l'impronta dal record;
- `sudo` viene dal `Layout`, o dal controllo `root` per i server non ancora installati;
- una connessione caduta si riapre una volta.

### 6.4 API del server (`admin-core-api`)

```rust
pub struct Endpoint { pub base_url: String, pub pin: Option<[u8; 32]> }  // pin: certificato di casa
pub struct Api;   // reqwest; con pin usa bookeeper_net::tls::pinned_client_config
impl Api { pub fn new(ep: Endpoint) -> Result<Api, AdminError>;
    pub async fn health(&self) -> Result<String /* version */, AdminError>;
    pub async fn setup_status(&self) -> Result<(bool /* needs_setup */, bool /* code_required */), AdminError>; }
/// Le chiamate con sessione: token dal portachiavi, rinnovo con `/auth/refresh` al primo 401, nuovi token salvati.
pub struct Session<'a> { /* api, secrets, id */ }
```

- **Il percorso è sempre `/api/v1`.** I corpi sono quelli di `packages/api/openapi.json`: `SetupRequest`, `LoginRequest`, `LibrariesRequest`, `RedeemRequest`, `InviteCreated`, `PersonOut`, …
- **`device_kind`** è `desktop`; **`device_name`** è «Bookeeper Admin su <nome del computer>».

### 6.5 Docker, installazione, collegamento (`admin-core-install`)

```rust
// docker.rs
pub struct Compose<'a> { pub layout: &'a Layout }
impl Compose<'_> { pub fn cmd(&self, args: &[&str]) -> Cmd; }  // docker compose -f <compose_file> -p <project> <args…>, sudo dal layout
pub async fn download_image(host: &dyn Host, net: &dyn Net, sink: &dyn Sink, id: &ServerId, op: OpKind,
                            base: &str, m: &Manifest, arch_key: &str, images_dir: &str) -> Result<String /* percorso */, AdminError>;
                            // passi `download` e `verify`
pub async fn load_image(host: &dyn Host, sink: &dyn Sink, id: &ServerId, op: OpKind, path: &str, sudo: bool) -> Result<String /* "bookeeper-server:<v>" */, AdminError>;
pub async fn container_started_at(host: &dyn Host, c: &Compose<'_>) -> Result<Option<String>, AdminError>;
pub async fn health_via(host: &dyn Host, net: &dyn Net, layout: &Layout, public_url: Option<&str>, pin: Option<[u8; 32]>) -> Result<String, AdminError>;
// install.rs
pub struct Timeouts { pub cert: Duration, pub health: Duration, pub poll: Duration }  // 180 s, 90 s, 2 s; nei test pochi ms
pub struct InstallCtx<'a> { pub host: &'a dyn Host, pub net: &'a dyn Net, pub sink: &'a dyn Sink, pub store: &'a Store,
                            pub secrets: &'a dyn Secrets, pub base: &'a str, pub pubkey: Option<&'a str>, pub id: ServerId,
                            pub local_dir: Option<PathBuf>, pub timeouts: Timeouts }
pub async fn checks(ctx: &InstallCtx<'_>) -> Result<Checks, AdminError>;
pub async fn install_docker(ctx: &InstallCtx<'_>) -> OpOutcome;
pub async fn check_domain(ctx: &InstallCtx<'_>, domain: &str) -> Result<DomainCheck, AdminError>;
pub async fn run(ctx: &InstallCtx<'_>) -> OpOutcome;   // riprende dal passo salvato
pub async fn owner_invite(ctx: &InstallCtx<'_>, reissue: bool) -> Result<OwnerInvite, AdminError>;
// adopt.rs
pub async fn scan(host: &dyn Host, sudo: bool) -> Result<Option<(AdoptFound, Layout)>, AdminError>;
```

### 6.6 Altri moduli

- **`update` (`admin-core-update`):**
  - `pub async fn run(ctx: &UpdateCtx<'_>, version: &str) -> OpOutcome;`
  - `pub async fn retry_rollback(ctx: &UpdateCtx<'_>) -> OpOutcome;`
  - `UpdateCtx` ha i campi di `InstallCtx`.
- **`probe` e `logs` (`admin-core-probe`):**
  - `pub async fn probe(ctx: &ProbeCtx<'_>) -> StatusSnapshot;` raccoglie i fatti, chiama `status::compute`, salva e emette. `ProbeCtx` ha i campi di `InstallCtx`, con `host: Option<&dyn Host>` (`None` quando la VPS non si raggiunge);
  - `pub async fn fetch(host: &dyn Host, layout: &Layout) -> Result<Vec<LogLine>, AdminError>;`
- **`keys` (`admin-core-ops`):**
  - `pub async fn google_check_candidate(host: &dyn Host, layout: &Layout, key: &str) -> Result<KeyStatus, AdminError>;`
  - `pub async fn google_save(...)`.

## 7. Le macchine e i comandi

- **I comandi canonici.** I test di `FakeHost` li riconoscono dal prefisso di `display()`. `D` è `layout.dir`, `F` è `compose_file`, `P` è `project`, `S` è `service`, `R` è `image_ref`:
  - `uname -m`, `cat /etc/os-release`, `id -u`, `sudo -n true`;
  - `docker version --format '{{.Server.Version}}'`, `docker compose version --short`;
  - `ss -H -ltnp`, `df -Pk <dir>`;
  - `docker ps -a --format '{{json .}}'`, `docker inspect <id>`;
  - `install -d -m 0750 D D/data D/images` (sulla VPS);
  - `curl -fL --retry 3 -# -o D/images/<file>.part <url>`, poi `mv D/images/<file>.part D/images/<file>`, poi `sha256sum D/images/<file>`;
  - `docker load -i <percorso>`, `docker tag <a> <b>`, `docker image inspect -f '{{.Id}}' R`, `docker image rm <ref>`;
  - `docker compose -f F -p P pull caddy`, `… up -d`, `… up -d S`, `… stop S`, `… restart S`, `… ps -q S`, `… down` (`… down -v` in casa per cancellare i dati);
  - `docker compose -f F -p P exec -T S bookeeper-server setup-code`;
  - `… exec -T S bookeeper-server fingerprint`;
  - `… exec -T S bookeeper-server snapshot --to /data/snapshots/pre-<v>.sqlite --keep 3`;
  - `… run --rm --no-deps -T S restore-snapshot --from /data/snapshots/pre-<v>.sqlite`;
  - `… exec -T S bookeeper-server check-source google`;
  - `docker run --rm --env-file D/.env.candidate R check-source google`;
  - `docker compose -f F -p P logs --since 24h --timestamps --no-color --tail 2000 S [caddy]`;
  - `curl -fsS --max-time 5 http://127.0.0.1:7842/api/v1/health` (sulla VPS, per distinguere «server fermo» da «proxy»).
- **`sudo`:** quando l'utente non è root, ogni comando che tocca Docker o `/opt` ha `sudo -n` davanti. `display()` lo mostra.
- **Docker sulla VPS:** si installa solo su Debian 12/13 e Ubuntu 22.04/24.04, con il repository apt ufficiale di Docker. Passi `dockerRepo`, `dockerPackages` (`docker-ce docker-ce-cli containerd.io docker-compose-plugin`) e `dockerService` (`systemctl enable --now docker`).
- **In casa** il download lo fa Admin con `reqwest`, in `<dati>/servers/<id>/images/`. La porta si prova con un `TcpListener` su `0.0.0.0:<porta>`. Il disco si legge con `sysinfo`, sul disco della cartella dati. Gli indirizzi di casa vengono da `if-addrs`, come `private_ipv4()` di `apps/desktop/src-tauri/src/sharing.rs`.

## 8. La disposizione e i modelli (`templates.rs`)

**Sulla VPS:** `D = /opt/bookeeper` per root; per un utente con sudo resta `/opt/bookeeper`, con `sudo`.

**`.bookeeper-admin.json`** (0644): `{"layout":1,"serverId":"<id>","proxy":"caddy|external"}`.

**Senza segno, una cartella esistente non si tocca:** `install` risponde `not_admin_managed` e propone il collegamento.

**`compose.yaml`** (0644), con Caddy:

```yaml
# Scritto da Bookeeper Admin.
name: bookeeper
services:
  server:
    image: bookeeper-server:current
    environment:
      BOOKEEPER_TLS: "off"
      BOOKEEPER_PUBLIC_URL: https://<dominio>
      BOOKEEPER_GOOGLE_BOOKS_KEY: ${BOOKEEPER_GOOGLE_BOOKS_KEY:-}
    volumes:
      - ./data:/data
    restart: unless-stopped
    mem_limit: 256m
  caddy:
    image: <caddy_image del manifest>
    ports:
      - "80:80"
      - "443:443"
      - "443:443/udp"
    volumes:
      - ./Caddyfile:/etc/caddy/Caddyfile:ro
      - caddy-data:/data
      - caddy-config:/config
    restart: unless-stopped
volumes:
  caddy-data:
  caddy-config:
```

**Con un server web non di Admin** (`external`):
- niente servizio `caddy` e niente volumi suoi;
- il server ha `ports: ["127.0.0.1:7842:7842"]`;
- `BOOKEEPER_PUBLIC_URL` è l'indirizzo scritto.

**`Caddyfile`** (0644):

```
{
	email <email>
}

<dominio> {
	encode zstd gzip
	reverse_proxy server:7842
}
```

Il blocco globale c'è solo con l'email.

**`.env`** (0600): `BOOKEEPER_GOOGLE_BOOKS_KEY=<chiave>`, oppure vuoto. Si scrive dallo standard input, mai con la chiave in un argomento.

**In casa:**
- `D = <dati>/servers/<id>`;
- `name: bookeeper-<short_id>`;
- il server ha `BOOKEEPER_TLS: self`, `BOOKEEPER_MDNS: "off"`, `ports: ["<porta>:7842"]`, e un volume con nome `data:/data`;
- niente Caddy, niente `BOOKEEPER_PUBLIC_URL`.
- `public_url` del record è `https://<ip di casa>:<porta>`. `tls_pin` è l'impronta letta con `fingerprint`, dopo l'avvio.

**Un server collegato** tiene i suoi file:
- `Layout` viene dalle etichette `com.docker.compose.project.working_dir`, `com.docker.compose.project.config_files`, `com.docker.compose.project` e `com.docker.compose.service` del container, e dalla sua immagine;
- `env_file` è `<working_dir>/.env` solo se il compose contiene `${BOOKEEPER_GOOGLE_BOOKS_KEY`.

## 9. I segreti

- **Nel portachiavi** (§6.1), account per server:
  - `ssh-key`: la chiave privata OpenSSH;
  - `access` e `refresh`: i token dell'API;
  - `setup-code`: JSON `{"code","startedAt"}`;
  - `google-key`: la chiave, per le ultime quattro lettere.
- **Senza portachiavi** (`probe` falso): `app_info.keychain = 'unavailable'`. Ogni comando che deve salvare un segreto risponde `keychain_unavailable`. Non c'è un ripiego su file.
- **La password SSH** non si salva. Vive in `Zeroizing` fino alla fine del comando.
- **La chiave di Google sulla VPS:**
  - va in `D/.env.candidate` (0600) dallo standard input;
  - si prova con `docker run --rm --env-file …`;
  - il file si cancella sempre, anche se la prova fallisce;
  - poi va in `.env`, conservando le altre righe.

## 10. Lo stato (`status::compute`)

```rust
pub enum Reach { Ok, VpsDown, ServerStopped, DockerOff, KeyRefused, HostKeyChanged }
pub struct Probe {
    pub install_half: bool, pub running_op: Option<OpKind>, pub reach: Reach,
    pub version: Option<String>, pub running_since: Option<String>, pub last_answer: Option<String>,
    pub rolled_back: Option<(String /* from */, String /* to */, String /* at */)>, pub rollback_failed: Option<String>,
    pub cert_not_after: Option<String>, pub cert_renew_error: bool, pub cert_managed_by_admin: bool,
    pub google: GoogleState, pub disk: Option<(u64, u64)>, pub latest: Option<String>,
    pub address: Option<String>, pub people: Option<u32>, pub pending_invites: Option<u32>,
    pub ssh: Option<SshFact /* ThisKey | Refused */>, pub now: String,
}
```

**La frase (`headline`)** è la prima vera di questo elenco. **`problems`** le contiene tutte, nello stesso ordine.

| # | Condizione | `headline` / problema | Parametri | Azione |
|---|---|---|---|---|
| 1 | `running_op` | `working` (non è un problema) | `op` | — |
| 2 | `install_half` | `installHalf` | — | `resume` |
| 3 | `rollback_failed` | `rollbackFailed` | `version` | `retryRollback` |
| 4 | `reach` VpsDown | `vpsDown` | `since` (`last_answer`) | `recheck` |
| 5 | ServerStopped | `serverStopped` | `since` | `restartServer` |
| 6 | DockerOff | `dockerOff` | — | `startDocker` |
| 7 | KeyRefused | `keyRefused` | — | `reenterPassword` |
| 8 | HostKeyChanged | `hostKeyChanged` | — | `openAccess` |
| 9 | `rolled_back` meno di 24 h fa | `updateRolledBack` | `from` (la versione che gira di nuovo), `to` (quella tentata) | `retryUpdate` |
| 10 | certificato a meno di 14 giorni | `certExpiring` | `days` | `retryRenewal` se gestito da Admin, se no `seeWhy` |
| 11 | `google` invalid | `googleInvalid` | — | `changeGoogleKey` |
| 12 | disco libero sotto 2 GiB | `diskLow` | `free` (byte) | — |
| 13 | `google` quota | `googleQuota` | — | — |
| 14 | `latest` | `updateAvailable` (non è un problema; `update = { version }`) | `version` | `update` |
| 15 | altrimenti | `allGood` | — | — |

**`tone`:**
- `work` con `running_op`;
- `unknown` con `install_half`;
- `warn` se c'è almeno un problema;
- altrimenti `ok`.
- `updateAvailable` resta `ok`.

**`facts`** viene dai campi del `Probe` con lo stesso nome (`version`, `address`, `httpsUntil` = `cert_not_after`, `diskFreeBytes`/`diskTotalBytes`, `google`, `runningSince`, `people`, `pendingInvites`, `ssh`, `lastAnswer`). `checkedAt` è `now`.

## 11. L'immagine sul sito e il rilascio (`release-pipeline`)

- **`scripts/server-manifest.mjs`** (con test) scrive `server-manifest.json` da una cartella di immagini:

  ```json
  {
    "version": "2.6.0",
    "pub_date": "2026-12-01T10:00:00Z",
    "notes": "…",
    "caddy_image": "caddy:2-alpine",
    "images": {
      "linux-amd64": { "file": "bookeeper-server-2.6.0-linux-amd64.tar.gz", "size": 0, "sha256": "…" },
      "linux-arm64": { "file": "bookeeper-server-2.6.0-linux-arm64.tar.gz", "size": 0, "sha256": "…" }
    }
  }
  ```

  `CADDY_IMAGE = "caddy:2-alpine"` è una costante dello script.
- **Il lavoro `docker` di `release.yml`:**
  - esporta le due immagini da `Dockerfile.release` (`docker buildx build --platform linux/<arch> --output type=docker,dest=… -t bookeeper-server:<v>`, poi `gzip -9`);
  - scrive il manifest;
  - lo firma con `npx --yes @tauri-apps/cli@2.12.6 signer sign server-manifest.json`, con `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` nell'ambiente: mai stampati, mai negli argomenti;
  - carica l'artefatto `server-images`.
  - Senza chiave: un avviso, e niente artefatto.
- **`scripts/updates-r2.mjs publish-server --version <v> --dir <cartella> --base <url>`** (in `scripts/r2/commands.mjs`, con test sul secchio finto):
  - carica `server/<v>/<file>`;
  - sposta i puntatori `server/stable.json` e `server/beta.json`, `{"version","manifest":"<base>/server/<v>/server-manifest.json"}`, secondo `manifestChannels`;
  - tiene le ultime tre versioni, più quelle puntate.
  - `cacheControl` mette `no-cache` anche su `server/(stable|beta).json`.
- **Bookeeper Admin** si costruisce nel lavoro `desktop`, dopo l'app:
  - `npm run tauri build -w @bookeeper/admin -- --target "$TARGET" --config <pubkey>`;
  - in `out/admin-installers` e `out/admin-updates`, con i nomi `Bookeeper-Admin_<v>_…` (senza spazi);
  - gli artefatti sono `admin-installers-<matrice>` e `admin-updates-<matrice>`. Mai `installers-*` o `updates-*`, che il pubblicatore dell'app unisce.
- **`publish-updates`** pubblica Admin con `publish --base "$UPDATES_BASE/admin"`, e l'immagine con `publish-server`. Le immagini e Admin non si copiano sulla VPS.
- **La release su GitHub** aggiunge `Bookeeper-Admin_*` a file e `SHA256SUMS`.
- **Il controllo `check`** confronta anche `apps/admin/package.json` con la versione del workspace.
- **`scripts/bk/version.mjs`** (`PKGS`) e `_testkit.mjs` (`VERSION_FILES`) contano `apps/admin`.
- **`scripts/workflows.test.mjs`** fissa i passi nuovi.
- **In `ci.yml`,** il lavoro Windows aggiunge `cargo clippy -p bookeeper-admin-core -p bookeeper-admin --all-targets -- -D warnings` e `cargo test -p bookeeper-admin-core`.

## 12. Il server: tre comandi (`server-cli`)

In `crates/bookeeper-server/src/config.rs` (`Command`) e `main.rs`; la logica in `crates/bookeeper-server/src/snapshot.rs` e nel nucleo.

- **`snapshot --to <file> [--keep N] [--data-dir]`:**
  - apre `bookeeper.sqlite` in sola lettura, con `rusqlite`, senza le migrazioni;
  - `VACUUM INTO` nel file, creando le cartelle;
  - rifiuta un file che esiste già;
  - con `--keep N`, toglie i `pre-*.sqlite` più vecchi della stessa cartella oltre gli N più recenti;
  - stampa il percorso.
- **Il lucchetto del server:** `run()` tiene `<data>/server.lock` chiuso con `std::fs::File::try_lock()` per tutta la vita del processo. Se il lucchetto è già preso, il server non parte: «un altro server usa già questa cartella».
- **`restore-snapshot --from <file> [--data-dir]`:**
  - controlla la copia con `PRAGMA quick_check`;
  - prova il lucchetto `<data>/server.lock`: occupato vuol dire «il server è acceso», ed esce con 1, senza toccare niente;
  - rinomina `bookeeper.sqlite`, `-wal` e `-shm` con il suffisso `.replaced-<AAAAMMGGThhmmssZ>`;
  - copia la copia al suo posto.
- **`check-source google [--google-books-key]`:**
  - stampa una riga JSON `{"source":"google","status":"ok|invalid_key|quota|unreachable|not_configured"}` ed esce con 0;
  - la prova è `bookeeper_core::lookup::google::check_key(http, base, key) -> KeyCheck`, in `google.rs`: una ricerca dell'ISBN 9788807900389, entro 10 s.
- **La classificazione di `check_key`:**
  - 200 → `ok`;
  - 429, o 403 con `dailyLimitExceeded`, `rateLimitExceeded`, `userRateLimitExceeded`, `quotaExceeded` o `RATE_LIMIT_EXCEEDED` → `quota`;
  - altri 400 e 403 → `invalid_key`;
  - 5xx, errore di rete o tempo scaduto → `unreachable`.

## 13. L'interfaccia: `apps/admin`

**Pila:**
- Vite 7, React 19, `react-router` 7 (`createHashRouter`), `zustand`;
- `@bookeeper/ui` (base, overlays, book) e `@bookeeper/i18n`;
- `qrcode`, come `apps/desktop/src/modules/devices/qr.ts`;
- `@tauri-apps/api`, `@tauri-apps/plugin-dialog`, `@tauri-apps/plugin-opener`, `@tauri-apps/plugin-updater`, `@tauri-apps/plugin-process`.
- `devUrl` `http://localhost:5176`.

**Le rotte:**

| Rotta | Vista | Compito |
|---|---|---|
| `/` | `list/ServersView` (con `FirstRun` se non ci sono server) | `admin-ui-list` |
| `/add`, `/add/:id` | `install/InstallWizard` | `admin-ui-install` |
| `/connect`, `/connect/:id` | `install/ConnectWizard` | `admin-ui-install` |
| `/server/:id/:area` | `server/ServerLayout` + l'area | `admin-ui-server` |

Le aree:
- `overview`, `updates`, `logs`, `settings`: `admin-ui-server`;
- `people`, `access`: `admin-ui-people`;
- `keys`, `domain`: `admin-ui-keys`.

**I file delle viste e delle aree** nascono stub in `admin-ui-scaffold`, ognuno con il suo export:
- `ServersView`, `FirstRun`, `InstallWizard`, `ConnectWizard`, `ServerLayout`;
- `OverviewArea`, `UpdatesArea`, `PeopleArea`, `KeysArea`, `DomainArea`, `AccessArea`, `LogsArea`, `ServerSettingsArea`;
- percorsi `src/server/areas/<area>/<Nome>.tsx`.

**Il kit di Admin** (`src/kit/`, `admin-ui-scaffold`):
- `StatusDot` (tono; `work` con l'alone e il respiro, fermo col movimento ridotto);
- `TechDetails` («Dettagli tecnici», chiuso di serie, compare con `opacity` e `translateY`);
- `StepList` (lista ordinata; fatto, in corso con `Spinner` e `FillBar`, in attesa; regione `aria-live="polite"` che annuncia i passi);
- `CopyField` (valore in monospazio e «Copia», poi «Copiata» per 2 s);
- `QrCode`;
- `PageTitle` (titolo Lora 28, riga sotto 13 px `--bk-text-faint`, azioni a destra);
- `SectionTitle` (`h2`: 12 px, 600, maiuscolo spaziato 0,06em, `--bk-text-muted`, come i gruppi delle Etichette);
- `Panel`;
- `actionTarget(action: ActionId, server: ServerSummary)` in `src/kit/actions.ts`: dove porta un'azione, per le schede e la Panoramica:
  - `resume` → `/add/:id`;
  - `update` → `/server/:id/updates?confirm=<versione>` (l'area apre la conferma);
  - `retryUpdate`, `retryRollback` → `/server/:id/updates`;
  - `reenterPassword`, `openAccess` → `/server/:id/access`;
  - `changeGoogleKey` → `/server/:id/keys`;
  - `retryRenewal`, `seeWhy` → `/server/:id/domain`;
  - `restartServer`, `startDocker`, `recheck` → una chiamata (`serverRestart`, `dockerStart`, `serverCheck`), non una rotta.
- Ogni componente del kit ha il suo test.

**Il guscio:**
- `TitleBar` di 36 px: segno e «Bookeeper Admin» (Lora 15) fuori dai server, «Impostazioni», i comandi della finestra come in `apps/desktop/src/shell/WindowControls.tsx`;
- `SettingsDialog`: lingua, tema, canale degli aggiornamenti di Admin, «Cerca aggiornamenti», versione.
- Lingua e tema si salvano in `localStorage`, dentro `try/catch`.

**Lo stato della pagina** (`src/bridge/hooks.tsx`, `admin-ui-scaffold`):
- `BridgeProvider`, `useBridge()`;
- `useServers()`: un `zustand` con l'elenco e gli stati. Carica all'avvio, ascolta `admin://status`, chiama `serverCheck` per ogni server all'apertura e ogni 5 minuti;
- `useLiveOp(id)`: l'ultima `ProgressEvent` per passo e le righe `TechLine` dell'operazione in corso, dagli eventi;
- `useAppInfo()`.

**I namespace i18n:**

| Namespace | Compito | Cosa contiene |
|---|---|---|
| `admin` | `admin-ui-scaffold` | guscio, Impostazioni di Admin, errori (`admin.errors.<code>`), frasi di stato e problemi (`admin.status.<headlineKey>`, `admin.problems.<problemId>`), azioni (`admin.actions.<actionId>`), passi (`admin.steps.<stepId>`), parole comuni |
| `alist` | `admin-ui-list` | elenco e primo avvio |
| `ainstall` | `admin-ui-install` | procedura guidata e collegamento |
| `aserver` | `admin-ui-server` | barra laterale, Panoramica, Aggiornamenti, Log, Impostazioni del server |
| `apeople` | `admin-ui-people` | Persone e inviti, Accesso, accesso all'account |
| `akeys` | `admin-ui-keys` | Chiavi delle fonti, Dominio e HTTPS |
| `msetup` | `apps-owner-invite` | la pagina del telefono |

I file stanno in `packages/i18n/src/locales/{it,en}/<namespace>.json`.

**Il mock** (`src/bridge/mock.ts`, `admin-ui-scaffold`):
- `createMockBridge(data: MockData, opts?: { delayMs?: number })` realizza ogni metodo da un `MockData` e registra le chiamate (`calls`);
- `MockData` ha un campo per ogni lettura del ponte, `scripts` per le operazioni (eventi con ritardo, poi l'esito) e `live` (eventi emessi all'iscrizione e mai finiti, per le catture);
- gli scenari stanno in `src/bridge/scenarios/<nome>.ts` (`export const scenario: Scenario = { name, route, data, theme? }`), raccolti con `import.meta.glob('./scenarios/*.ts', { eager: true })`;
- `#scenario=<nome>` sceglie lo scenario e la rotta iniziale. Senza, c'è lo scenario `list` fuori da Tauri, e il ponte vero dentro Tauri.

**Gli scenari** (gli schizzi da rifare):

| Scenario | Schizzo | Compito |
|---|---|---|
| `list` | 01 | `admin-ui-list` |
| `first-run` | 02 | `admin-ui-list` |
| `many` | 13 | `admin-ui-list` |
| `checks` | 03 | `admin-ui-install` |
| `address` | 04 | `admin-ui-install` |
| `installing` | 05 | `admin-ui-install` |
| `owner-invite` | 06 | `admin-ui-install` |
| `done` | 07 | `admin-ui-install` |
| `adopt` | — | `admin-ui-install` |
| `overview` | 08 | `admin-ui-server` |
| `rolled-back` | 09 | `admin-ui-server` |
| `logs` | 15 | `admin-ui-server` |
| `uninstall` | 16 | `admin-ui-server` |
| `dark` | 14 | `admin-ui-server` |
| `updating` | — | `admin-ui-server` |
| `people` | 10 | `admin-ui-people` |
| `signin` | — | `admin-ui-people` |
| `access` | 12 | `admin-ui-people` |
| `keys` | 11 | `admin-ui-keys` |
| `domain` | — | `admin-ui-keys` |

**I dati finti** sono sintetici, come negli schizzi: Libreria Rossi, `libri.famigliarossi.it`, 203.0.113.24, 198.51.100.7.

**I test di stile e copia** (come `apps/setup`):
- `src/adminStyles.test.ts`: niente colori letterali, niente gradini grezzi, ogni `var(--x)` esiste, movimento solo dentro `prefers-reduced-motion: no-preference`;
- `src/adminCopy.test.ts`: apostrofi tipografici in tutti i namespace di Admin;
- `src/adminTranslationKeys.test.ts`: ogni chiave usata esiste in it e en.

**La finestra:** 1120×720, minimo 880×600, senza cornice.

**Le misure** sono quelle degli schizzi e del brief:
- colonna centrale 960 px;
- schede larghe almeno 300 px, raggio 12, `--bk-shadow-1`;
- barra laterale 224 px;
- voci di 36 px.

## 14. Telefono e computer: il primo invito (`apps-owner-invite`)

- **Telefono,** un modulo nuovo `apps/mobile/src/modules/setup/`, raccolto da solo come gli altri. La rotta pubblica è `/setup`:
  - legge `code` dalla query;
  - il modulo «Crea la tua libreria» ha nome della libreria, il tuo nome, email, password e «Ripeti la password». Limiti: nome fino a 80 caratteri, password da 8 a 256, come `apps/desktop/src/modules/welcome/validate.ts`;
  - il codice si mostra come `K7Q2-••••-••••`.
  - Prima `setupStatus()`:
    - se `needs_setup` è falso, «Questa libreria esiste già. Chiedi un invito a chi la gestisce.»;
    - altrimenti `setup({ …, device_kind: 'mobile', device_name })`, poi la sessione come in `usePairing`, e `/search`.
  - Gli errori:
    - `setup_code_invalid`: «Il codice non vale più: chiedine uno nuovo a chi ha installato il server.»;
    - 429: «Troppi tentativi. Riprova fra qualche minuto.»
  - Con una sessione già aperta, la pagina dice che il telefono è già collegato, come `AlreadyPaired`.
- **Computer:** in `CreateServerCard` / `useCreateOnServer`, se l'indirizzo incollato è un link `…/#/setup?code=…`, l'indirizzo diventa l'origine e il codice va nel suo campo.
