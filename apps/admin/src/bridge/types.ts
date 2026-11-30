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
