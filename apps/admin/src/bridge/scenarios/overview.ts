import type { Facts, JournalEntry, ProgressEvent, ServerSummary, StatusSnapshot, TechLine } from '../types';
import { emptyMockData, type Scenario } from '../mock';

// The routes of the scenarios spell the id out: `mock.ts` loads every scenario while it loads, so a constant of this file may not exist yet.
// The server of the sketches `08` to `16`: Libreria Rossi. The other scenarios of the server pages build on it.
const DAY = 24 * 60 * 60_000;
const GB = 1e9;

/** Today at `h:m`, local time: the sketches say «Controllato alle 21:14» whatever the day. */
export const todayAt = (h: number, m: number, s = 0): string => {
  const d = new Date();
  d.setHours(h, m, s, 0);
  return d.toISOString();
};
export const daysAgo = (n: number, h = 21, m = 0): string => {
  const d = new Date(Date.now() - n * DAY);
  d.setHours(h, m, 0, 0);
  return d.toISOString();
};
export const inDays = (n: number): string => new Date(Date.now() + n * DAY).toISOString();

export const ROSSI_ID = 'rossi';

export function rossiFacts(over: Partial<Facts> = {}): Facts {
  return {
    version: '2.5.0',
    address: null,
    httpsUntil: inDays(60),
    diskFreeBytes: 395 * GB,
    diskTotalBytes: 480 * GB,
    google: 'active',
    runningSince: new Date(Date.now() - 3 * DAY - 60 * 60_000).toISOString(),
    people: 4,
    pendingInvites: 1,
    ssh: 'thisKey',
    lastAnswer: todayAt(21, 13),
    ...over,
  };
}

export function rossiStatus(over: Partial<StatusSnapshot> = {}): StatusSnapshot {
  return {
    checkedAt: todayAt(21, 14),
    tone: 'ok',
    headline: { key: 'allGood', params: {} },
    problems: [],
    facts: rossiFacts(),
    update: null,
    ...over,
  };
}

export const rossiJournal = (): JournalEntry[] => [
  { at: todayAt(21, 2), kind: 'rolledBack', params: { from: '2.5.0', to: '2.5.1' } },
  { at: daysAgo(2, 21, 3), kind: 'updated', params: { from: '2.4.1', to: '2.5.0' } },
  { at: daysAgo(3, 18, 30), kind: 'inviteCreated', params: {} },
  { at: daysAgo(5, 10, 12), kind: 'keySaved', params: {} },
];

export function rossiServer(over: Partial<ServerSummary> = {}): ServerSummary {
  return {
    id: ROSSI_ID,
    name: 'Libreria Rossi',
    place: 'vps',
    vps: { host: '203.0.113.24', port: 22, user: 'root' },
    origin: 'installed',
    address: { kind: 'caddy', domain: 'libri.famigliarossi.it', email: null },
    publicUrl: 'https://libri.famigliarossi.it',
    channel: 'stable',
    install: null,
    status: rossiStatus(),
    account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
    journal: [],
    ...over,
  };
}

export const rossiRelease = () => ({
  current: '2.5.0',
  latest: { version: '2.5.1', pubDate: daysAgo(0, 9, 0), notes: 'Correzioni alla ricerca ISBN.' },
  channel: 'stable' as const,
});

/** The lines and steps of an update that went wrong at the last step, as the sketch `09` reads them. */
export function failedUpdateEvents(): { progress: ProgressEvent[]; tech: TechLine[] } {
  const step = (s: ProgressEvent['step'], state: ProgressEvent['state']): ProgressEvent => ({
    serverId: ROSSI_ID,
    op: 'update',
    step: s,
    state,
    fraction: null,
    bytes: null,
  });
  const line = (kind: TechLine['kind'], text: string): TechLine => ({ serverId: ROSSI_ID, op: 'update', kind, text });
  return {
    progress: [step('download', 'done'), step('verify', 'done'), step('snapshot', 'done'), step('switch', 'done'), step('health', 'failed')],
    tech: [
      line('ok', 'immagine 2.5.1 scaricata e controllata (sha256 4f1c…9a2e)'),
      line('ok', 'copia del database: snapshots/pre-2.5.1.sqlite'),
      line('err', 'health: nessuna risposta in 90 s · log: «migration 0009 failed: disk I/O error»'),
      line('ok', 'ripristinati il database e l’immagine 2.5.0 · health: ok 2.5.0'),
    ],
  };
}

/** Sketch 08: two things to fix, a new version and the rest in order. */
export const scenario: Scenario = {
  name: 'overview',
  route: '/server/rossi/overview',
  get data() {
    const status = rossiStatus({
      tone: 'warn',
      headline: { key: 'certExpiring', params: { days: 6 } },
      problems: [
        { id: 'certExpiring', params: { days: 6, reason: 'port80' }, action: 'retryRenewal' },
        { id: 'googleQuota', params: {}, action: 'changeGoogleKey' },
      ],
      facts: rossiFacts({ httpsUntil: inDays(6), google: 'quota' }),
      update: { version: '2.5.1' },
    });
    return {
      ...emptyMockData(),
      servers: [rossiServer({ status, journal: rossiJournal() })],
      release: rossiRelease(),
    };
  },
};
