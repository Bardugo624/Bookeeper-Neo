import type { Facts, ServerSummary, StatusSnapshot } from '../bridge/types';

/** Synthetic servers of the sketches (`01`, `13`): the dates are relative to now, so the cards always read fresh. */
const minutesAgo = (m: number) => new Date(Date.now() - m * 60_000).toISOString();
const hoursAgo = (h: number) => minutesAgo(h * 60);
const inDays = (d: number) => new Date(Date.now() + d * 24 * 60 * 60_000).toISOString();

const GB = 1e9;

function facts(over: Partial<Facts>): Facts {
  return {
    version: '2.5.1',
    address: null,
    httpsUntil: null,
    diskFreeBytes: 41 * GB,
    diskTotalBytes: 120 * GB,
    google: 'active',
    runningSince: hoursAgo(72),
    people: 4,
    pendingInvites: 0,
    ssh: null,
    lastAnswer: minutesAgo(1),
    ...over,
  };
}

function server(over: Partial<ServerSummary> & Pick<ServerSummary, 'id' | 'name'>): ServerSummary {
  return {
    place: 'vps',
    vps: null,
    origin: 'installed',
    address: null,
    publicUrl: null,
    channel: 'stable',
    install: null,
    status: null,
    account: null,
    journal: [],
    ...over,
  };
}

const ok = (checkedAt: string, f: Facts, update: StatusSnapshot['update'] = null): StatusSnapshot => ({
  checkedAt,
  tone: 'ok',
  headline: update ? { key: 'updateAvailable', params: { version: update.version } } : { key: 'allGood', params: {} },
  problems: [],
  facts: f,
  update,
});

export const casa = (): ServerSummary =>
  server({
    id: 'casa',
    name: 'Casa',
    place: 'local',
    address: { kind: 'home', lanIp: '192.168.1.20', port: 7842 },
    publicUrl: 'http://192.168.1.20:7842',
    status: ok(minutesAgo(2), facts({ address: '192.168.1.20:7842' })),
  });

export const rossi = (): ServerSummary =>
  server({
    id: 'rossi',
    name: 'Libreria Rossi',
    vps: { host: '203.0.113.24', port: 22, user: 'root' },
    address: { kind: 'caddy', domain: 'libri.famigliarossi.it', email: null },
    publicUrl: 'https://libri.famigliarossi.it',
    status: ok(minutesAgo(3), facts({ version: '2.5.0', httpsUntil: inDays(60), diskFreeBytes: 395 * GB, diskTotalBytes: 480 * GB, ssh: 'thisKey' }), {
      version: '2.5.1',
    }),
  });

/** The same server, updating: the status says `work` and `MANY_LIVE` plays the steps. */
export const rossiUpdating = (): ServerSummary => {
  const base = rossi();
  return {
    ...base,
    status: {
      ...base.status!,
      tone: 'work',
      headline: { key: 'working', params: { op: 'update', version: '2.5.1' } },
    },
  };
};

export const faro = (): ServerSummary =>
  server({
    id: 'faro',
    name: 'Il Faro',
    vps: { host: '198.51.100.9', port: 22, user: 'root' },
    address: { kind: 'caddy', domain: 'biblioteca.ilfaro.org', email: null },
    publicUrl: 'https://biblioteca.ilfaro.org',
    status: {
      checkedAt: minutesAgo(1),
      tone: 'warn',
      headline: { key: 'serverStopped', params: { since: hoursAgo(2) } },
      problems: [{ id: 'serverStopped', params: { since: hoursAgo(2) }, action: 'restartServer' }],
      facts: facts({ version: '2.5.1', lastAnswer: hoursAgo(2), ssh: 'thisKey', diskFreeBytes: null, google: 'unknown' }),
      update: null,
    },
  });

export const nonnaLucia = (): ServerSummary =>
  server({
    id: 'lucia',
    name: 'Nonna Lucia',
    vps: { host: '203.0.113.60', port: 22, user: 'root' },
    address: { kind: 'caddy', domain: 'libri.lucia.name', email: null },
    publicUrl: 'https://libri.lucia.name',
    status: {
      checkedAt: minutesAgo(4),
      tone: 'warn',
      headline: { key: 'certExpiring', params: { days: 6 } },
      problems: [{ id: 'certExpiring', params: { days: 6 }, action: 'seeWhy' }],
      facts: facts({ version: '2.5.1', httpsUntil: inDays(6), diskFreeBytes: 18 * GB, google: 'none', ssh: 'thisKey' }),
      update: null,
    },
  });

export const scuola = (): ServerSummary =>
  server({
    id: 'scuola',
    name: 'Scuola',
    vps: { host: '198.51.100.7', port: 22, user: 'root' },
    install: { step: 'address', done: ['where', 'access', 'checks'], updatedAt: hoursAgo(24) },
  });
