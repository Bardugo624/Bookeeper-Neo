import { rossi } from '../../list/sample';
import { emptyMockData, type MockData, type Scenario } from '../mock';
import type { ServerSummary, SourceStat } from '../types';

const inMinutes = (m: number) => new Date(Date.now() + m * 60_000).toISOString();

const stat = (id: string, avgMs: number | null): SourceStat => ({ id, configured: true, calls: 40, found: 31, failed: 0, avgMs, pausedUntil: null });

/** Libreria Rossi, with Google refusing the key: the amber dot, and the problem the Panoramica would show. */
export function rossiGoogleInvalid(): ServerSummary {
  const base = rossi();
  return {
    ...base,
    account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
    status: {
      ...base.status!,
      tone: 'warn',
      headline: { key: 'googleInvalid', params: {} },
      problems: [{ id: 'googleInvalid', params: {}, action: 'changeGoogleKey' }],
      facts: { ...base.status!.facts, google: 'invalid' },
      update: null,
    },
  };
}

// `mock.ts` collects the scenarios while it loads: `data` is read later, once `emptyMockData` exists.
/** Sketch 11: Google no longer accepts the key; the other sources answer. */
export const scenario: Scenario = {
  name: 'keys',
  route: '/server/rossi/keys',
  get data(): MockData {
    return {
      ...emptyMockData(),
      servers: [rossiGoogleInvalid()],
      googleKey: { status: 'invalid', last4: 'k3Qa', editable: true },
      sourceStats: [
        stat('sbn', 1200),
        stat('open-library', 800),
        stat('loc', 950),
        stat('dnb', 1100),
        stat('bnf', 1400),
        { ...stat('bne', null), pausedUntil: inMinutes(90) },
      ],
    };
  },
};
