import type { MockData, Scenario } from '../mock';
import { DOMAIN, allGood, vpsData } from '../../install/fixtures';

// Sketch 07: the server is ready; the first invitation is still unused.
function build(): MockData {
  const data = vpsData('done', { publicUrl: `https://${DOMAIN}`, status: allGood('2.5.1') });
  data.tls = {
    kind: 'webpki',
    domain: DOMAIN,
    issuer: 'Let’s Encrypt',
    notAfter: '2027-02-28T10:00:00Z',
    fingerprint: null,
    phrase: null,
    managedBy: 'admin',
    email: null,
    lastRenewalError: null,
  };
  return data;
}

export const scenario: Scenario = {
  name: 'done',
  route: '/add/vps-1',
  get data() {
    return build();
  },
};
