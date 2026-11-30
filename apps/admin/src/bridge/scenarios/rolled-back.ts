import { emptyMockData, type Scenario } from '../mock';
import { daysAgo, failedUpdateEvents, rossiFacts, rossiJournal, rossiRelease, rossiServer, rossiStatus, todayAt } from './overview';

/** Sketch 09: the update to 2.5.1 did not work and the server went back to 2.5.0. */
export const scenario: Scenario = {
  name: 'rolled-back',
  route: '/server/rossi/updates',
  get data() {
    const status = rossiStatus({
      tone: 'warn',
      headline: { key: 'updateRolledBack', params: { from: '2.5.0', to: '2.5.1' } },
      problems: [{ id: 'updateRolledBack', params: { from: '2.5.0', to: '2.5.1' }, action: 'retryUpdate' }],
      facts: rossiFacts({ pendingInvites: 0 }),
      update: { version: '2.5.1' },
    });
    const { progress, tech } = failedUpdateEvents();
    return {
      ...emptyMockData(),
      servers: [rossiServer({ status, journal: rossiJournal() })],
      release: rossiRelease(),
      history: [
        { at: todayAt(21, 2), from: '2.5.0', to: '2.5.1', result: 'rolledBack' as const, seconds: 112 },
        { at: daysAgo(2, 21, 3), from: '2.4.1', to: '2.5.0', result: 'ok' as const, seconds: 64 },
        { at: daysAgo(3, 18, 30), from: '2.4.0', to: '2.4.1', result: 'ok' as const, seconds: 61 },
      ],
      live: [
        ...progress.map((event) => ({ type: 'progress' as const, event })),
        ...tech.map((event) => ({ type: 'tech' as const, event })),
      ],
    };
  },
};
