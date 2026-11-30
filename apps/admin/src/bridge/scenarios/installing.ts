import type { MockData, MockEvent, Scenario } from '../mock';
import { vpsData } from '../../install/fixtures';

const line = (kind: 'cmd' | 'out' | 'ok', text: string): MockEvent => ({
  type: 'tech',
  event: { serverId: 'vps-1', op: 'install', kind, text },
});

// Sketch 05: the download is at 76 %; the run never ends, so the picture stays.
function build(): MockData {
  const data = vpsData('install');
  data.live = [
    { type: 'progress', event: { serverId: 'vps-1', op: 'install', step: 'prepare', state: 'done', fraction: null, bytes: null } },
    {
      type: 'progress',
      event: { serverId: 'vps-1', op: 'install', step: 'download', state: 'running', fraction: 0.76, bytes: { done: 31_200_000, total: 41_000_000 } },
    },
    line('cmd', 'install -d -m 0750 /opt/bookeeper/data /opt/bookeeper/images'),
    line('ok', 'ok · 0,1 s'),
    line('cmd', 'curl -fL -o images/bookeeper-server-2.5.1-linux-amd64.tar.gz'),
    line('out', 'https://updates.neokeeper.dev/v2/server/2.5.1/…'),
    line('out', '31,2 MB di 41,0 MB · 4,8 MB/s'),
  ];
  // A pause longer than anyone waits: the run does not finish.
  data.scripts = { installRun: { events: [{ delayMs: 2_000_000_000, ...line('out', '') }], outcome: { ok: true } } };
  return data;
}

export const scenario: Scenario = {
  name: 'installing',
  route: '/add/vps-1',
  get data() {
    return build();
  },
};
