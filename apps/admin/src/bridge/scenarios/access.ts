import { rossi } from '../../list/sample';
import { emptyMockData, type MockData, type Scenario } from '../mock';
import type { ServerSummary } from '../types';

const DAY = 24 * 60 * 60_000;

/** The same server, whose VPS refuses the key: the status says so. */
const refusing = (): ServerSummary => {
  const base = rossi();
  const status = base.status!;
  return {
    ...base,
    account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
    status: {
      ...status,
      tone: 'warn',
      headline: { key: 'keyRefused', params: {} },
      problems: [{ id: 'keyRefused', params: {}, action: 'reenterPassword' }],
      facts: { ...status.facts, ssh: 'refused' },
    },
  };
};

/** Sketch 12: the VPS refused the key of this computer. */
export const scenario: Scenario = {
  name: 'access',
  route: '/server/rossi/access',
  get data(): MockData {
    return {
      ...emptyMockData(),
      servers: [refusing()],
      access: {
        vps: { host: '203.0.113.24', port: 22, user: 'root' },
        keyFingerprint: 'SHA256:q3VbN8mYk2uLw5RZpA0cX7dTqJ1eHs4gFo9iBnKlT0w',
        keyAlgo: 'ed25519',
        hostKey: { fingerprint: 'SHA256:9fXkR2vLmQ8sNc4YtW1pDh6EoJ3bUaZg7iKxCnVfa1E', seenAt: new Date(Date.now() - 0 * DAY).toISOString() },
        refused: true,
        account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
      },
    };
  },
};
