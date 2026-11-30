import { emptyMockData, type Scenario } from '../mock';

// `mock.ts` collects the scenarios while it loads: `data` is read later, once `emptyMockData` exists.
/** Sketch 02: no server yet. */
export const scenario: Scenario = {
  name: 'first-run',
  route: '/',
  get data() {
    return emptyMockData();
  },
};
