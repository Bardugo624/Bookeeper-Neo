import type { LogLine } from '../types';
import { emptyMockData, type Scenario } from '../mock';
import { inDays, rossiFacts, rossiServer, rossiStatus, todayAt } from './overview';

/** Sketch 15: the log of the server and of Caddy, with a warning and an error in it. */
export const scenario: Scenario = {
  name: 'logs',
  route: '/server/rossi/logs',
  get data() {
    const line = (h: number, m: number, s: number, service: LogLine['service'], level: LogLine['level'], text: string): LogLine => ({
      at: todayAt(h, m, s),
      service,
      level,
      text,
    });
    const status = rossiStatus({
      tone: 'warn',
      headline: { key: 'certExpiring', params: { days: 6 } },
      problems: [
        { id: 'certExpiring', params: { days: 6 }, action: 'retryRenewal' },
        { id: 'googleQuota', params: {}, action: 'changeGoogleKey' },
      ],
      facts: rossiFacts({ httpsUntil: inDays(6), google: 'quota' }),
      update: { version: '2.5.1' },
    });
    return {
      ...emptyMockData(),
      servers: [rossiServer({ status })],
      logs: ([
        line(21, 14, 2, 'server', 'info', 'GET /api/v1/health 200 · 2 ms'),
        line(21, 13, 40, 'server', 'info', 'lookup 9788807900389 · sbn found · 1180 ms'),
        line(21, 12, 0, 'server', 'info', 'lookup queue · 0 due · next in 300 s'),
        line(21, 5, 13, 'server', 'warn', 'lookup google · quota exceeded (429) · breaker open 3600 s'),
        line(20, 41, 22, 'server', 'info', 'invite created · role reader · expires 2026-12-07'),
        line(20, 12, 9, 'server', 'info', 'GET /api/v1/books?page=2 200 · 14 ms'),
        line(19, 58, 31, 'caddy', 'error', 'acme: challenge failed for libri.famigliarossi.it: connection refused :80'),
        line(19, 58, 30, 'caddy', 'info', 'obtaining certificate for libri.famigliarossi.it'),
      ] satisfies LogLine[]),
    };
  },
};
