import { emptyMockData, type Scenario } from '../mock';
import { rossiJournal, rossiServer } from './overview';

/** Sketch 14: the Overview with everything in order, in the dark theme. */
export const scenario: Scenario = {
  name: 'dark',
  route: '/server/rossi/overview',
  theme: 'dark',
  get data() {
    return { ...emptyMockData(), servers: [rossiServer({ journal: rossiJournal().slice(1) })] };
  },
};
