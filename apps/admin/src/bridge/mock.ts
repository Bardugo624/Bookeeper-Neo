import { AdminError } from './errors';
import type {
  AccessInfo,
  AdoptFound,
  ApiAccount,
  AppInfo,
  AppUpdate,
  Bridge,
  Checks,
  CmdError,
  CreatedInvite,
  DomainCheck,
  GoogleKeyInfo,
  GoogleKeySave,
  HistoryEntry,
  Invite,
  LibraryRef,
  LogLine,
  OpOutcome,
  OwnerInvite,
  Person,
  ProgressEvent,
  ReleaseInfo,
  ServerId,
  ServerSummary,
  SourceStat,
  StatusEvent,
  StatusSnapshot,
  TechLine,
  TlsInfo,
} from './types';
import type { ConnectResult } from './types';

/** An event of a script, or of `live`: emitted to the listeners of its kind. */
export type MockEvent = { delayMs?: number } & (
  | { type: 'progress'; event: ProgressEvent }
  | { type: 'tech'; event: TechLine }
  | { type: 'status'; event: StatusEvent }
);

/** What a long operation does in the mock: its events, in order, and then its outcome. */
export interface MockScript {
  events: MockEvent[];
  outcome: OpOutcome;
}

/** The methods that run an operation, and so can have a script. */
export type ScriptName =
  | 'serverUninstall'
  | 'serverRestart'
  | 'installDocker'
  | 'installRun'
  | 'updateRun'
  | 'rollbackRetry'
  | 'caddyRestart'
  | 'domainChange'
  | 'sshRotateKey'
  | 'sshReinstallKey';

export type MockMethod = Exclude<keyof Bridge, 'forcedTheme'>;

/** Everything the mock answers: a field for each read of the bridge. */
export interface MockData {
  app: AppInfo;
  appUpdate: AppUpdate | null;
  servers: ServerSummary[];
  /** The answer of `serverCheck` for a server; without one, the server's own saved status. */
  checks: Record<ServerId, StatusSnapshot>;
  localAddresses: string[];
  newServerId: ServerId;
  sshPublicKey: string;
  connect: ConnectResult;
  installChecks: Checks | null;
  domainCheck: DomainCheck | null;
  ownerInvite: OwnerInvite;
  adopt: AdoptFound | null;
  account: ApiAccount;
  libraries: LibraryRef[];
  people: Person[];
  invites: Invite[];
  createdInvite: CreatedInvite;
  release: ReleaseInfo;
  history: HistoryEntry[];
  googleKey: GoogleKeyInfo;
  googleKeySave: GoogleKeySave;
  sourceStats: SourceStat[] | null;
  tls: TlsInfo | null;
  access: AccessInfo | null;
  logs: LogLine[];
  /** The operations that emit events and then resolve with an outcome. */
  scripts: Partial<Record<ScriptName, MockScript>>;
  /** Emitted when a listener subscribes, and never finished: for the screenshots. */
  live: MockEvent[];
  /** A method that rejects, with its error. */
  errors: Partial<Record<MockMethod, CmdError | AdminError['code']>>;
}

export interface Scenario {
  name: string;
  /** The hash route the page opens on. */
  route: string;
  data: MockData;
  theme?: 'dark';
}

export interface MockCall {
  method: MockMethod;
  args: unknown[];
}

export type MockBridge = Bridge & { readonly calls: MockCall[] };

export interface MockOptions {
  /** How long every call takes; 0 by default. */
  delayMs?: number;
  forcedTheme?: 'dark';
}

const EMPTY_APP: AppInfo = { version: '2.5.0', platform: 'windows', computerName: 'PC-Rossi', keychain: 'ok' };

export function emptyMockData(): MockData {
  return {
    app: { ...EMPTY_APP },
    appUpdate: null,
    servers: [],
    checks: {},
    localAddresses: [],
    newServerId: 'new',
    sshPublicKey: '',
    connect: { state: 'ok' },
    installChecks: null,
    domainCheck: null,
    ownerInvite: { url: '', code: '' },
    adopt: null,
    account: { displayName: '', role: 'owner', libraryName: '' },
    libraries: [],
    people: [],
    invites: [],
    createdInvite: { link: '', code: '', role: 'member', expiresAt: '1970-01-01T00:00:00Z' },
    release: { current: null, latest: null, channel: 'stable' },
    history: [],
    googleKey: { status: 'none', last4: null, editable: true },
    googleKeySave: { status: 'ok', saved: true },
    sourceStats: null,
    tls: null,
    access: null,
    logs: [],
    scripts: {},
    live: [],
    errors: {},
  };
}

const wait = (ms: number) => (ms > 0 ? new Promise<void>((r) => setTimeout(r, ms)) : Promise.resolve());

const OK: OpOutcome = { ok: true };

export function createMockBridge(source: MockData, opts: MockOptions = {}): MockBridge {
  const data: MockData = structuredClone(source);
  const delayMs = opts.delayMs ?? 0;
  const calls: MockCall[] = [];
  const progress = new Set<(e: ProgressEvent) => void>();
  const tech = new Set<(l: TechLine) => void>();
  const status = new Set<(e: StatusEvent) => void>();

  const emit = (ev: MockEvent) => {
    if (ev.type === 'progress') progress.forEach((h) => h(ev.event));
    else if (ev.type === 'tech') tech.forEach((h) => h(ev.event));
    else status.forEach((h) => h(ev.event));
  };

  const server = (id: ServerId): ServerSummary => {
    const found = data.servers.find((s) => s.id === id);
    if (!found) throw new AdminError('not_found');
    return found;
  };

  /** Records the call, waits, rejects when `errors` says so; otherwise runs `body`. */
  async function run<T>(method: MockMethod, args: unknown[], body: () => T | Promise<T>): Promise<T> {
    calls.push({ method, args });
    await wait(delayMs);
    const failure = data.errors[method];
    if (failure) {
      throw typeof failure === 'string' ? new AdminError(failure) : new AdminError(failure.code, failure.detail);
    }
    return body();
  }

  /** An operation: its script's events in order, then its outcome. */
  async function operation(method: ScriptName, args: unknown[], after?: (outcome: OpOutcome) => void): Promise<OpOutcome> {
    return run(method, args, async () => {
      const script = data.scripts[method];
      if (!script) {
        after?.(OK);
        return OK;
      }
      for (const ev of script.events) {
        await wait(ev.delayMs ?? 0);
        emit(ev);
      }
      after?.(script.outcome);
      return script.outcome;
    });
  }

  /** Subscribes `handler`, then plays the `live` events of its kind. */
  function subscribe<T>(set: Set<(v: T) => void>, type: MockEvent['type'], handler: (v: T) => void): Promise<() => void> {
    set.add(handler);
    const mine = data.live.filter((e) => e.type === type);
    if (mine.length > 0) {
      void (async () => {
        for (const ev of mine) {
          await wait(ev.delayMs ?? 0);
          if (!set.has(handler)) return;
          (handler as (v: unknown) => void)(ev.event);
        }
      })();
    }
    return Promise.resolve(() => {
      set.delete(handler);
    });
  }

  const patchServer = (id: ServerId, patch: Partial<ServerSummary>) => {
    Object.assign(server(id), patch);
  };

  const bridge: MockBridge = {
    calls,
    ...(opts.forcedTheme ? { forcedTheme: opts.forcedTheme } : {}),
    appInfo: () => run('appInfo', [], () => data.app),
    appUpdateCheck: (channel) => run('appUpdateCheck', [channel], () => data.appUpdate),
    appUpdateInstall: () => run('appUpdateInstall', [], () => undefined),
    openExternal: (url) => run('openExternal', [url], () => undefined),
    pickKeyFile: () => run('pickKeyFile', [], () => null),
    pickSavePath: (defaultName) => run('pickSavePath', [defaultName], () => null),
    copyText: (text) => run('copyText', [text], () => undefined),
    minimize: () => run('minimize', [], () => undefined),
    toggleMaximize: () => run('toggleMaximize', [], () => undefined),
    close: () => run('close', [], () => undefined),
    isMaximized: () => run('isMaximized', [], () => false),
    onResized: (handler) => run('onResized', [handler], () => () => undefined),

    serversList: () => run('serversList', [], () => structuredClone(data.servers)),
    serverCheck: (id) =>
      run('serverCheck', [id], () => {
        const s = server(id);
        const snapshot = data.checks[id] ?? s.status;
        if (!snapshot) throw new AdminError('not_found');
        return snapshot;
      }),
    serverRename: (id, name) => run('serverRename', [id, name], () => patchServer(id, { name })),
    serverSetChannel: (id, channel) => run('serverSetChannel', [id, channel], () => patchServer(id, { channel })),
    serverForget: (id) =>
      run('serverForget', [id], () => {
        server(id);
        data.servers = data.servers.filter((s) => s.id !== id);
      }),
    serverUninstall: (id, deleteData) =>
      operation('serverUninstall', [id, deleteData], (outcome) => {
        if (outcome.ok) data.servers = data.servers.filter((s) => s.id !== id);
      }),
    serverRestart: (id) => operation('serverRestart', [id]),
    dockerStart: () => run('dockerStart', [], () => undefined),
    localAddresses: () => run('localAddresses', [], () => data.localAddresses),

    installStart: (place, name, vps) => run('installStart', [place, name, vps], () => data.newServerId),
    sshPublicKey: (id) => run('sshPublicKey', [id], () => data.sshPublicKey),
    vpsConnect: (id, auth) => run('vpsConnect', [id, auth], () => data.connect),
    vpsTrustHostKey: (id, fingerprint) => run('vpsTrustHostKey', [id, fingerprint], () => undefined),
    installChecks: (id) =>
      run('installChecks', [id], () => {
        if (!data.installChecks) throw new AdminError('not_found');
        return data.installChecks;
      }),
    installDocker: (id) => operation('installDocker', [id]),
    checkDomain: (id, domain) =>
      run('checkDomain', [id, domain], () => {
        if (!data.domainCheck) throw new AdminError('not_found');
        return { ...data.domainCheck, domain };
      }),
    installSetAddress: (id, address) => run('installSetAddress', [id, address], () => patchServer(id, { address })),
    installRun: (id) => operation('installRun', [id]),
    ownerInvite: (id, reissue) => run('ownerInvite', [id, reissue], () => data.ownerInvite),
    installFinish: (id) => run('installFinish', [id], () => patchServer(id, { install: null })),
    installAbandon: (id) =>
      run('installAbandon', [id], () => {
        data.servers = data.servers.filter((s) => s.id !== id);
      }),
    adoptScan: (id) => run('adoptScan', [id], () => data.adopt),
    adoptConfirm: (id) => run('adoptConfirm', [id], () => patchServer(id, { origin: 'adopted', install: null })),

    createOwner: (id, form) =>
      run('createOwner', [id, form], () => {
        const account: ApiAccount = { ...data.account, displayName: form.displayName, libraryName: form.libraryName, role: 'owner' };
        patchServer(id, { account });
        return account;
      }),
    apiLibraries: (id, email, password) => run('apiLibraries', [id, email, password], () => data.libraries),
    apiLogin: (id, email, password, libraryId) =>
      run('apiLogin', [id, email, password, libraryId], () => {
        const library = data.libraries.find((l) => l.id === libraryId);
        const account: ApiAccount = library ? { ...data.account, libraryName: library.name } : data.account;
        patchServer(id, { account });
        return account;
      }),
    apiPair: (id, code) =>
      run('apiPair', [id, code], () => {
        patchServer(id, { account: data.account });
        return data.account;
      }),
    apiLogout: (id) => run('apiLogout', [id], () => patchServer(id, { account: null })),

    peopleList: (id) => run('peopleList', [id], () => data.people),
    invitesList: (id) => run('invitesList', [id], () => data.invites),
    inviteCreate: (id, role, expiresInDays) =>
      run('inviteCreate', [id, role, expiresInDays], () => {
        const created: CreatedInvite = { ...data.createdInvite, role };
        data.invites = [
          ...data.invites,
          {
            id: `invite-${data.invites.length + 1}`,
            role,
            createdBy: data.account.displayName,
            createdAt: new Date().toISOString(),
            expiresAt: created.expiresAt,
          },
        ];
        return created;
      }),
    inviteRevoke: (id, inviteId) =>
      run('inviteRevoke', [id, inviteId], () => {
        data.invites = data.invites.filter((i) => i.id !== inviteId);
      }),
    personSetRole: (id, userId, role) =>
      run('personSetRole', [id, userId, role], () => {
        data.people = data.people.map((p) => (p.id === userId ? { ...p, role } : p));
      }),
    personRemove: (id, userId) =>
      run('personRemove', [id, userId], () => {
        data.people = data.people.filter((p) => p.id !== userId);
      }),
    personMakeOwner: (id, userId) =>
      run('personMakeOwner', [id, userId], () => {
        data.people = data.people.map((p) => (p.id === userId ? { ...p, role: 'owner' } : p.isMe ? { ...p, role: 'admin' } : p));
      }),

    releaseInfo: (id) => run('releaseInfo', [id], () => ({ ...data.release, channel: server(id).channel })),
    updateRun: (id, version) => operation('updateRun', [id, version]),
    rollbackRetry: (id) => operation('rollbackRetry', [id]),
    updateHistory: (id) => run('updateHistory', [id], () => data.history),

    googleKeyInfo: (id) => run('googleKeyInfo', [id], () => data.googleKey),
    googleKeySave: (id, key, force) =>
      run('googleKeySave', [id, key, force], () => {
        if (data.googleKeySave.saved) {
          data.googleKey = { ...data.googleKey, status: 'active', last4: key.slice(-4) };
        }
        return data.googleKeySave;
      }),
    googleKeyRemove: (id) =>
      run('googleKeyRemove', [id], () => {
        data.googleKey = { ...data.googleKey, status: 'none', last4: null };
      }),
    sourceStats: (id) => run('sourceStats', [id], () => data.sourceStats),

    tlsInfo: (id) =>
      run('tlsInfo', [id], () => {
        if (!data.tls) throw new AdminError('not_found');
        return data.tls;
      }),
    caddyRestart: (id) => operation('caddyRestart', [id]),
    domainChange: (id, domain, email) => operation('domainChange', [id, domain, email]),

    accessInfo: (id) =>
      run('accessInfo', [id], () => {
        if (!data.access) throw new AdminError('not_found');
        return data.access;
      }),
    sshRotateKey: (id) => operation('sshRotateKey', [id]),
    sshReinstallKey: (id, password) => operation('sshReinstallKey', [id, password]),
    sshUseKeyFile: (id, path, passphrase) => run('sshUseKeyFile', [id, path, passphrase], () => undefined),

    logsFetch: (id) => run('logsFetch', [id], () => data.logs),
    logsSave: (id, path) => run('logsSave', [id, path], () => undefined),

    onProgress: (handler) => subscribe(progress, 'progress', handler),
    onTech: (handler) => subscribe(tech, 'tech', handler),
    onStatus: (handler) => subscribe(status, 'status', handler),
  };
  return bridge;
}

// The scenarios of the sketches, one file each in `scenarios/` (written by the screens' own tasks).
const modules = import.meta.glob<{ scenario: Scenario }>('./scenarios/*.ts', { eager: true });

export const SCENARIOS: Record<string, Scenario> = Object.fromEntries(
  Object.values(modules)
    .filter((m) => m.scenario)
    .map((m) => [m.scenario.name, m.scenario]),
);

/** `#scenario=<name>`: that scenario, or an empty one on `/`. */
export function scenarioFromHash(hash: string): Scenario {
  const name = /(?:^|[#&?/])scenario=([\w-]+)/.exec(hash)?.[1] ?? '';
  return SCENARIOS[name] ?? { name, route: '/', data: emptyMockData() };
}
