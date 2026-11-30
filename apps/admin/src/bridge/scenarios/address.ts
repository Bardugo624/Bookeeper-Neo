import type { Scenario } from '../mock';
import { vpsData } from '../../install/fixtures';

// Sketch 04: the domain is chosen and the lookup says it points here.
export const scenario: Scenario = {
  name: 'address',
  route: '/add/vps-1',
  get data() {
    return vpsData('address');
  },
};
