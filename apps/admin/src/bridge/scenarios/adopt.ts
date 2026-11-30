import type { MockData, Scenario } from '../mock';
import { vpsData } from '../../install/fixtures';

// «Collega un server»: a Bookeeper found on the VPS, behind a web server that is not Admin’s.
function build(): MockData {
  const data = vpsData('checks', { address: null });
  data.adopt = {
    dir: '/opt/bookeeper',
    service: 'bookeeper',
    imageRef: 'bookeeper-server:deploy',
    version: '2.5.0',
    proxy: 'external',
    publicUrl: 'https://libri.famigliarossi.it',
    googleKeyFromEnv: true,
  };
  return data;
}

export const scenario: Scenario = {
  name: 'adopt',
  route: '/connect/vps-1',
  get data() {
    return build();
  },
};
