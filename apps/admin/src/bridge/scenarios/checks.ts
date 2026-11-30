import type { MockData, Scenario } from '../mock';
import { emptyData, LOCAL_ORDER, halfInstalled } from '../../install/fixtures';

// Sketch 03: Docker is missing on this computer.
function build(): MockData {
  const data = emptyData();
  data.servers = [halfInstalled({ id: 'casa', name: 'Casa', place: 'local' }, LOCAL_ORDER, 'checks')];
  data.installChecks = {
    place: 'local',
    os: 'Windows 11',
    arch: 'amd64',
    canInstallDocker: false,
    items: [
      { id: 'docker', state: 'problem', params: {}, fix: 'downloadDocker' },
      { id: 'port', state: 'ok', params: { port: 7842 }, fix: null },
      { id: 'disk', state: 'ok', params: { free: 41e9 }, fix: null },
      { id: 'system', state: 'ok', params: {}, fix: null },
    ],
  };
  return data;
}

// `data` is read when the scenario is opened: `mock.ts` loads the scenarios before it defines its own helpers.
export const scenario: Scenario = {
  name: 'checks',
  route: '/add/casa',
  get data() {
    return build();
  },
};
