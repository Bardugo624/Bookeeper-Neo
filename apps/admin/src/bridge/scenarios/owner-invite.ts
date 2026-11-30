import type { Scenario } from '../mock';
import { vpsData } from '../../install/fixtures';

// Sketch 06: the invitation of the owner.
export const scenario: Scenario = {
  name: 'owner-invite',
  route: '/add/vps-1',
  get data() {
    return vpsData('invite');
  },
};
