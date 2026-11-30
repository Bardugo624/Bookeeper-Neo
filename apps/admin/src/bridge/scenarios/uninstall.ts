import { emptyMockData, type Scenario } from '../mock';
import { rossiServer } from './overview';

/** Sketch 16: the settings of the server with the confirmation of «Disinstalla Bookeeper» open. */
export const scenario: Scenario = {
  name: 'uninstall',
  route: '/server/rossi/settings?confirm=uninstall',
  get data() {
    return { ...emptyMockData(), servers: [rossiServer()] };
  },
};
