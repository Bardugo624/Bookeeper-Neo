import { casa, faro, nonnaLucia, rossiUpdating, scuola } from '../../list/sample';
import { emptyMockData, type MockEvent, type Scenario } from '../mock';
import type { StepId } from '../types';

const step = (s: StepId, state: 'running' | 'done', fraction: number | null = null): MockEvent => ({
  type: 'progress',
  event: { serverId: 'rossi', op: 'update', step: s, state, fraction, bytes: null },
});

// `mock.ts` collects the scenarios while it loads: `data` is read later, once `emptyMockData` exists.
/** Sketch 13: five servers; Libreria Rossi is updating, at step 4 of 5, and stays there for the capture. */
export const scenario: Scenario = {
  name: 'many',
  route: '/',
  get data() {
    return {
      ...emptyMockData(),
      servers: [casa(), faro(), rossiUpdating(), nonnaLucia(), scuola()],
      live: [step('download', 'done'), step('verify', 'done'), step('snapshot', 'done'), step('switch', 'running', 0.6)],
    };
  },
};
