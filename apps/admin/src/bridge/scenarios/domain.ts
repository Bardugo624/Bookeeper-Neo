import { rossi } from '../../list/sample';
import { emptyMockData, type MockData, type Scenario } from '../mock';

const inDays = (d: number) => new Date(Date.now() + d * 24 * 60 * 60_000).toISOString();

// `mock.ts` collects the scenarios while it loads: `data` is read later, once `emptyMockData` exists.
/** Caddy of Admin, with the last renewal that did not work. */
export const scenario: Scenario = {
  name: 'domain',
  route: '/server/rossi/domain',
  get data(): MockData {
    const base = rossi();
    return {
      ...emptyMockData(),
      servers: [
        {
          ...base,
          status: {
            ...base.status!,
            tone: 'warn',
            headline: { key: 'certExpiring', params: { days: 6 } },
            problems: [{ id: 'certExpiring', params: { days: 6 }, action: 'retryRenewal' }],
            facts: { ...base.status!.facts, httpsUntil: inDays(6) },
          },
        },
      ],
      tls: {
        kind: 'webpki',
        domain: 'libri.famigliarossi.it',
        issuer: 'Let’s Encrypt',
        notAfter: inDays(6),
        fingerprint: '3A:9F:C2:71:0B:E4:5D:88:16:AB:7C:20:F3:4E:91:D5:62:08:BC:37:A1:5F:E9:44:0D:B6:72:9A:13:CE:80:2B',
        phrase: null,
        managedBy: 'admin',
        email: 'marta@famigliarossi.it',
        lastRenewalError: 'Let’s Encrypt non ha potuto raggiungere libri.famigliarossi.it sulla porta 80: connection timed out.',
      },
      domainCheck: { domain: '', addresses: ['203.0.113.24'], pointsHere: true, port80: 'free', port443: 'free', busyBy: null },
    };
  },
};
