import type { ProgressEvent } from '../types';
import { emptyMockData, type MockEvent, type Scenario } from '../mock';
import { ROSSI_ID, rossiFacts, rossiRelease, rossiServer, rossiStatus } from './overview';

const step = (s: ProgressEvent['step'], state: ProgressEvent['state'], fraction: number | null = null): ProgressEvent => ({
  serverId: ROSSI_ID,
  op: 'update',
  step: s,
  state,
  fraction,
  bytes: null,
});

/** The update to 2.5.1 at the fourth step: «Avvio il server nuovo». */
export const scenario: Scenario = {
  name: 'updating',
  route: '/server/rossi/updates',
  get data() {
    const status = rossiStatus({
      tone: 'work',
      headline: { key: 'working', params: { op: 'update', version: '2.5.1' } },
      facts: rossiFacts({ pendingInvites: 0 }),
      update: { version: '2.5.1' },
    });
    return {
      ...emptyMockData(),
      servers: [rossiServer({ status })],
      release: rossiRelease(),
      live: ([
        { type: 'progress', event: step('download', 'done') },
        { type: 'progress', event: step('verify', 'done') },
        { type: 'progress', event: step('snapshot', 'done') },
        { type: 'progress', event: step('switch', 'running', 0.4) },
        { type: 'tech', event: { serverId: ROSSI_ID, op: 'update', kind: 'ok', text: 'immagine 2.5.1 scaricata e controllata' } },
        { type: 'tech', event: { serverId: ROSSI_ID, op: 'update', kind: 'ok', text: 'copia del database: snapshots/pre-2.5.1.sqlite' } },
        { type: 'tech', event: { serverId: ROSSI_ID, op: 'update', kind: 'cmd', text: 'docker compose up -d server' } },
      ] satisfies MockEvent[]),
    };
  },
};
