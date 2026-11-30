import { casa, rossi } from '../../list/sample';
import { emptyMockData, type Scenario } from '../mock';

// `mock.ts` collects the scenarios while it loads: `data` is read later, once `emptyMockData` exists.
/** Sketch 01: two servers, one with an update. */
export const scenario: Scenario = {
  name: 'list',
  route: '/',
  get data() {
    return { ...emptyMockData(), servers: [casa(), rossi()] };
  },
};
