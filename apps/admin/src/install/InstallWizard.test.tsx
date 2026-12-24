import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import { AdminError } from '../bridge/errors';
import { createMockBridge, emptyMockData, SCENARIOS, type MockData } from '../bridge/mock';
import type { Checks, MockScript } from '../bridge';
import { LOCAL_ORDER, VPS, VPS_ORDER, halfInstalled, vpsData } from './fixtures';
import { renderWizard } from './harness';

const calls = (h: { bridge: { calls: Array<{ method: string; args: unknown[] }> } }, method: string) =>
  h.bridge.calls.filter((c) => c.method === method);

const okChecks: Checks = {
  place: 'local',
  os: 'Ubuntu 24.04',
  arch: 'amd64',
  canInstallDocker: false,
  items: [
    { id: 'docker', state: 'ok', params: {}, fix: null },
    { id: 'port', state: 'ok', params: {}, fix: null },
    { id: 'disk', state: 'ok', params: { free: 41e9 }, fix: null },
    { id: 'system', state: 'ok', params: {}, fix: null },
  ],
};

const installScript: MockScript = {
  events: [
    { type: 'progress', event: { serverId: 'new', op: 'install', step: 'prepare', state: 'done', fraction: null, bytes: null } },
    { type: 'progress', event: { serverId: 'new', op: 'install', step: 'download', state: 'done', fraction: 1, bytes: null } },
    { type: 'progress', event: { serverId: 'new', op: 'install', step: 'health', state: 'done', fraction: null, bytes: null } },
  ],
  outcome: { ok: true },
};

beforeEach(() => localStorage.clear());

describe('InstallWizard', () => {
  it('a_half_installed_local_server_turns_the_local_choice_off', async () => {
    renderWizard('/add?place=local', { servers: [halfInstalled({ id: 'casa', name: 'Casa', place: 'local' }, LOCAL_ORDER, 'checks')] });
    expect(await screen.findByRole('heading', { name: 'Dove lo installo?' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /Su questo computer/ })).toBeDisabled();
  });

  it('a_new_local_server_goes_through_the_steps', async () => {
    const user = userEvent.setup();
    // The record only exists once «Continua» has started it: until then the list is empty.
    const data = {
      ...emptyMockData(),
      servers: [halfInstalled({ id: 'new', name: 'Casa', place: 'local' }, LOCAL_ORDER, 'checks')],
      newServerId: 'new',
      installChecks: okChecks,
      localAddresses: ['192.168.1.20'],
      ownerInvite: { url: 'https://192.168.1.20:7842/#/setup?code=AAAA-BBBB-CCCC', code: 'AAAA-BBBB-CCCC' },
      tls: { kind: 'self', domain: null, issuer: null, notAfter: null, fingerprint: 'AA:BB', phrase: 'cielo arancia', managedBy: 'server', email: null, lastRenewalError: null },
      scripts: { installRun: installScript },
    } as MockData;
    const bridge = createMockBridge(data);
    const list = bridge.serversList;
    let started = false;
    bridge.serversList = async () => (started ? list() : []);
    const start = bridge.installStart;
    bridge.installStart = async (...a) => {
      started = true;
      return start(...a);
    };
    const h = renderWizard('/add?place=local', {}, bridge);

    // Dove: the name is «Casa»; Continua starts the installation record.
    expect(await screen.findByRole('heading', { name: 'Dove lo installo?' })).toBeInTheDocument();
    expect(screen.getByLabelText('Nome nell’elenco')).toHaveValue('Casa');
    expect(screen.getByRole('listitem', { current: 'step' })).toHaveTextContent('Dove');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    expect(calls(h, 'installStart')[0]?.args).toEqual(['local', 'Casa', null]);

    // Controlli
    expect(await screen.findByRole('heading', { name: 'Controllo questo computer' })).toBeInTheDocument();
    await user.click(await screen.findByRole('button', { name: 'Continua' }));

    // Indirizzo: at home, the address of this computer and the port.
    expect(await screen.findByRole('heading', { name: 'Come lo raggiungeranno le app' })).toBeInTheDocument();
    expect(await screen.findByText('https://192.168.1.20:7842')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    await waitFor(() => expect(calls(h, 'installSetAddress')[0]?.args).toEqual(['new', { kind: 'home', lanIp: '192.168.1.20', port: 7842 }]));

    // Installazione: starts by itself.
    expect(await screen.findByRole('heading', { name: 'Installo Bookeeper su questo computer' })).toBeInTheDocument();
    expect(await screen.findByText('Bookeeper è installato.')).toBeInTheDocument();
    expect(calls(h, 'installRun')).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Continua' }));

    // Il primo invito, Fonti
    expect(await screen.findByRole('heading', { name: 'Il primo invito' })).toBeInTheDocument();
    await user.click(await screen.findByRole('button', { name: 'Continua' }));
    expect(await screen.findByRole('heading', { name: 'Le fonti dei libri' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Salta' }));

    // Fatto: the verification phrase at home.
    expect(await screen.findByRole('heading', { name: 'Il server è pronto' })).toBeInTheDocument();
    expect(await screen.findByText(/cielo arancia/)).toBeInTheDocument();
    expect(screen.getByText('https://192.168.1.20:7842')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Vai al server' }));
    await waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/server/new/overview'));
    expect(calls(h, 'installFinish')[0]?.args).toEqual(['new']);
  });

  it('a_vps_asks_for_the_host_key_then_continues', async () => {
    const user = userEvent.setup();
    const bridge = createMockBridge({
      ...emptyMockData(),
      servers: [halfInstalled({ id: 'vps-1', name: 'La mia VPS', place: 'vps', vps: VPS }, VPS_ORDER, 'access')],
      installChecks: { ...okChecks, place: 'vps' },
    });
    let n = 0;
    bridge.vpsConnect = async (id, auth) => {
      bridge.calls.push({ method: 'vpsConnect', args: [id, auth] });
      return n++ === 0 ? { state: 'hostKey', fingerprint: 'SHA256:q1w2e3' } : { state: 'ok' };
    };
    const h = renderWizard('/add/vps-1', {}, bridge);

    expect(await screen.findByRole('heading', { name: 'Come entro la prima volta?' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /Con la password/ })).toBeChecked();
    expect(screen.getByRole('listitem', { current: 'step' })).toHaveTextContent('Accesso');
    await user.type(screen.getByLabelText('Password dell’utente root'), 'segreta');
    await user.click(screen.getByRole('button', { name: 'Continua' }));

    const box = await screen.findByRole('group', { name: 'Impronta della VPS' });
    expect(within(box).getByText('SHA256:q1w2e3').tagName).toBe('P');
    expect(within(box).getByText('Se il fornitore te la mostra, confrontala.')).toBeInTheDocument();
    expect(calls(h, 'vpsTrustHostKey')).toHaveLength(0);
    await user.click(within(box).getByRole('button', { name: 'Sì, è lei' }));

    expect(calls(h, 'vpsTrustHostKey')[0]?.args).toEqual(['vps-1', 'SHA256:q1w2e3']);
    expect(await screen.findByRole('heading', { name: 'Controllo la VPS' })).toBeInTheDocument();
    expect(calls(h, 'vpsConnect').map((c) => c.args[1])).toEqual([
      { kind: 'password', password: 'segreta' },
      { kind: 'password', password: 'segreta' },
    ]);
  });

  it('shows the public key of this computer and tries it', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/add/vps-1', {
      servers: [halfInstalled({ id: 'vps-1', name: 'La mia VPS', place: 'vps', vps: VPS }, VPS_ORDER, 'access')],
      sshPublicKey: 'ssh-ed25519 AAAAC3 bookeeper-admin@PC-Rossi',
      installChecks: { ...okChecks, place: 'vps' },
    });
    await user.click(await screen.findByRole('radio', { name: /Con la chiave di questo computer/ }));
    expect(await screen.findByText('ssh-ed25519 AAAAC3 bookeeper-admin@PC-Rossi')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Ho messo la chiave, prova' }));
    expect(calls(h, 'vpsConnect')[0]?.args).toEqual(['vps-1', { kind: 'thisKey' }]);
    expect(await screen.findByRole('heading', { name: 'Controllo la VPS' })).toBeInTheDocument();
  });

  it('says why the VPS refused, with the sentence of the code', async () => {
    const user = userEvent.setup();
    renderWizard('/add/vps-1', {
      servers: [halfInstalled({ id: 'vps-1', name: 'La mia VPS', place: 'vps', vps: VPS }, VPS_ORDER, 'access')],
      errors: { vpsConnect: 'ssh_auth_refused' },
    });
    await user.type(await screen.findByLabelText('Password dell’utente root'), 'sbagliata');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('La VPS ha rifiutato l’accesso.');
  });

  it('docker_missing_offers_the_download', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/add/casa', SCENARIOS.checks!.data);
    expect(await screen.findByText('Serve Docker Desktop')).toBeInTheDocument();
    expect(screen.getByText(/È gratuito per uso personale, per lo studio e per le organizzazioni piccole\./)).toBeInTheDocument();
    // The rows, with the problem marked, and no way forward.
    expect(screen.getByText('41 GB liberi, ne bastano 2')).toBeInTheDocument();
    expect(screen.getByText('Windows 11, 64 bit')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Continua' })).not.toBeInTheDocument();
    expect(screen.getByText('Puoi chiudere: la prossima volta riparto da qui.')).toBeInTheDocument();
    // «Dettagli tecnici» is closed, and has the other engine inside.
    const toggle = screen.getByRole('button', { name: 'Dettagli tecnici' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await user.click(toggle);
    expect(screen.getByText(/Rancher Desktop/)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Scarica Docker Desktop' }));
    expect(calls(h, 'openExternal')[0]?.args).toEqual(['https://www.docker.com/products/docker-desktop/']);
    await user.click(screen.getByRole('button', { name: 'Ho installato Docker, ricontrolla' }));
    await waitFor(() => expect(calls(h, 'installChecks')).toHaveLength(2));
  });

  it('points Linux to the guide of Docker Engine', async () => {
    const user = userEvent.setup();
    const data = SCENARIOS.checks!.data;
    data.app = { ...data.app, platform: 'linux' };
    const h = renderWizard('/add/casa', data);
    await user.click(await screen.findByRole('button', { name: 'Scarica Docker Desktop' }));
    await waitFor(() => expect(calls(h, 'openExternal')[0]?.args).toEqual(['https://docs.docker.com/engine/install/']));
  });

  it('installs Docker on a VPS only after the button, with its steps', async () => {
    const user = userEvent.setup();
    const data = vpsData('checks');
    data.installChecks = {
      place: 'vps',
      os: 'Ubuntu 24.04',
      arch: 'amd64',
      canInstallDocker: true,
      items: [{ id: 'docker', state: 'problem', params: {}, fix: 'installDocker' }],
    };
    data.scripts = {
      installDocker: {
        events: [{ type: 'progress', event: { serverId: 'vps-1', op: 'docker', step: 'dockerRepo', state: 'done', fraction: null, bytes: null } }],
        outcome: { ok: true },
      },
    };
    const h = renderWizard('/add/vps-1', data);
    await screen.findByText('Docker non c’è sulla VPS');
    expect(calls(h, 'installDocker')).toHaveLength(0);
    await user.click(screen.getByRole('button', { name: 'Installa Docker' }));
    expect(calls(h, 'installDocker')).toHaveLength(1);
    expect(await screen.findByText('Aggiungo il deposito di Docker')).toBeInTheDocument();
  });

  it('busy_ports_switch_to_the_external_choice', async () => {
    const user = userEvent.setup();
    const data = vpsData('checks', { address: null });
    data.installChecks = {
      place: 'vps',
      os: 'Ubuntu 24.04',
      arch: 'amd64',
      canInstallDocker: false,
      items: [{ id: 'ports', state: 'problem', params: { busyBy: 'nginx' }, fix: 'useExternal' }],
    };
    const h = renderWizard('/add/vps-1', data);
    expect(await screen.findByText('usata da nginx')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Uso il mio server web' }));
    expect(await screen.findByRole('heading', { name: 'Come lo raggiungeranno le app' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /Ho già un server web/ })).toBeChecked();
    expect(screen.getByLabelText('Indirizzo pubblico')).toBeInTheDocument();

    // Closed and taken up again: the choice is still there, until an address is saved.
    h.unmount();
    renderWizard('/add/vps-1', vpsData('address', { address: null }));
    expect(await screen.findByRole('radio', { name: /Ho già un server web/ })).toBeChecked();
    await user.type(screen.getByLabelText('Indirizzo pubblico'), 'https://libri.famigliarossi.it');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    await waitFor(() => expect(localStorage.length).toBe(0));
  });

  it('proposes the other port when the app shares the 7842', async () => {
    const user = userEvent.setup();
    const data = SCENARIOS.checks!.data;
    data.installChecks = {
      place: 'local',
      os: 'Windows 11',
      arch: 'amd64',
      canInstallDocker: false,
      items: [{ id: 'sharing', state: 'problem', params: { port: 7842, suggested: 7843 }, fix: 'changePort' }],
    };
    data.localAddresses = ['192.168.1.20'];
    const h = renderWizard('/add/casa', data);
    await user.click(await screen.findByRole('button', { name: 'Usa la porta 7843' }));
    expect(await screen.findByLabelText('Porta')).toHaveValue('7843');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    await waitFor(() => expect(calls(h, 'installSetAddress')[0]?.args[1]).toEqual({ kind: 'home', lanIp: '192.168.1.20', port: 7843 }));
  });

  it('offers to connect a Bookeeper that is already there', async () => {
    const user = userEvent.setup();
    const data = vpsData('checks');
    data.installChecks = {
      place: 'vps',
      os: 'Ubuntu 24.04',
      arch: 'amd64',
      canInstallDocker: false,
      items: [{ id: 'existing', state: 'problem', params: {}, fix: 'adopt' }],
    };
    data.adopt = SCENARIOS.adopt!.data.adopt;
    renderWizard('/add/vps-1', data);
    await user.click(await screen.findByRole('button', { name: 'Collegalo' }));
    expect(await screen.findByText(/Ho trovato Bookeeper 2\.5\.0 in \/opt\/bookeeper/)).toBeInTheDocument();
  });

  it('offers to connect a Bookeeper that is already there behind a busy web server', async () => {
    const data = vpsData('checks');
    data.installChecks = {
      place: 'vps',
      os: 'Ubuntu 24.04',
      arch: 'amd64',
      canInstallDocker: false,
      items: [
        { id: 'ports', state: 'problem', params: { busyBy: 'caddy' }, fix: 'useExternal' },
        { id: 'existing', state: 'problem', params: {}, fix: 'adopt' },
      ],
    };
    renderWizard('/add/vps-1', data);
    expect(await screen.findByRole('button', { name: 'Collegalo' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Uso il mio server web' })).not.toBeInTheDocument();
  });

  it('the_domain_is_checked_while_typing', async () => {
    const user = userEvent.setup();
    const data: MockData = vpsData('address', { address: null });
    const h = renderWizard('/add/vps-1', data);
    const domain = await screen.findByLabelText('Dominio');
    expect(screen.getByText('Consigliato')).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /Con il mio dominio/ })).toBeChecked();
    expect(screen.getByRole('button', { name: 'Continua' })).toBeDisabled();

    await user.type(domain, 'libri.famigliarossi.it');
    // Nothing is asked while the keys come; one lookup when the writing stops.
    expect(calls(h, 'checkDomain')).toHaveLength(0);
    expect(await screen.findByText('Il dominio porta a questa VPS. Le porte 80 e 443 sono libere.', {}, { timeout: 3000 })).toBeInTheDocument();
    expect(calls(h, 'checkDomain').map((c) => c.args)).toEqual([['vps-1', 'libri.famigliarossi.it']]);

    await user.type(screen.getByLabelText('Email per gli avvisi del certificato (facoltativa)'), 'io@famigliarossi.it');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    await waitFor(() =>
      expect(calls(h, 'installSetAddress')[0]?.args).toEqual(['vps-1', { kind: 'caddy', domain: 'libri.famigliarossi.it', email: 'io@famigliarossi.it' }]),
    );
  });

  it('warns when the domain points elsewhere', async () => {
    const data = vpsData('address');
    data.domainCheck = { domain: 'x', addresses: ['198.51.100.7'], pointsHere: false, port80: 'free', port443: 'free', busyBy: null };
    renderWizard('/add/vps-1', data);
    expect(await screen.findByText('Il dominio non porta a questa VPS. Oggi punta a 198.51.100.7.', {}, { timeout: 3000 })).toBeInTheDocument();
  });

  it('shows the example lines for an existing web server inside the technical details', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/add/vps-1', vpsData('address', { address: null }));
    await user.click(await screen.findByRole('radio', { name: /Ho già un server web/ }));
    await user.type(screen.getByLabelText('Indirizzo pubblico'), 'https://libri.famigliarossi.it');
    await user.click(screen.getByRole('button', { name: 'Dettagli tecnici' }));
    expect(screen.getByText('reverse_proxy 127.0.0.1:7842', { exact: false })).toBeInTheDocument();
    expect(screen.getByText('proxy_pass http://127.0.0.1:7842;', { exact: false })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    await waitFor(() => expect(calls(h, 'installSetAddress')[0]?.args[1]).toEqual({ kind: 'external', publicUrl: 'https://libri.famigliarossi.it' }));
  });

  it('a_failed_install_offers_retry_and_keeps_done_steps', async () => {
    const user = userEvent.setup();
    const data = vpsData('install');
    data.scripts = {
      installRun: {
        events: [
          { type: 'progress', event: { serverId: 'vps-1', op: 'install', step: 'prepare', state: 'done', fraction: null, bytes: null } },
          { type: 'progress', event: { serverId: 'vps-1', op: 'install', step: 'download', state: 'failed', fraction: null, bytes: null } },
        ],
        outcome: { ok: false, error: 'download_failed', step: 'download', rolledBack: false, detail: 'curl: (22)' },
      },
    };
    const h = renderWizard('/add/vps-1', data);
    expect(await screen.findByText('Il download non è riuscito. Controlla la rete e riprova.')).toBeInTheDocument();
    const done = () => screen.getByText('Preparo la cartella di Bookeeper').closest('li');
    expect(done()).toHaveAttribute('data-state', 'done');
    expect(screen.getByText('Scarico Bookeeper Server 2.5.1 dal sito di Bookeeper').closest('li')).toHaveAttribute('data-state', 'failed');
    expect(screen.queryByRole('button', { name: 'Continua' })).not.toBeInTheDocument();
    expect(calls(h, 'installRun')).toHaveLength(1);

    await user.click(screen.getByRole('button', { name: 'Riprova' }));
    await waitFor(() => expect(calls(h, 'installRun')).toHaveLength(2));
    expect(await screen.findByText('Il download non è riuscito. Controlla la rete e riprova.')).toBeInTheDocument();
    expect(done()).toHaveAttribute('data-state', 'done');
  });

  it('shows the running step with its bar and the technical details open', async () => {
    renderWizard('/add/vps-1', SCENARIOS.installing!.data);
    expect(await screen.findByText('31 di 41 MB')).toBeInTheDocument();
    expect(screen.getByRole('progressbar', { name: /Scarico Bookeeper Server 2\.5\.1/ })).toHaveAttribute('aria-valuenow', '76');
    expect(screen.getByText('Aspetto il certificato per libri.famigliarossi.it')).toBeInTheDocument();
    expect(screen.getByText('Avvio il server e Caddy')).toBeInTheDocument();
    expect(await screen.findByText(/curl -fL -o images/)).toBeInTheDocument();
  });

  it('the_owner_invite_shows_qr_link_and_email', async () => {
    const user = userEvent.setup();
    const data = SCENARIOS['owner-invite']!.data;
    const h = renderWizard('/add/vps-1', data);
    expect(await screen.findByRole('img', { name: 'Codice QR dell’invito del proprietario' })).toBeInTheDocument();
    expect(screen.getByText('https://libri.famigliarossi.it/#/setup?code=KQ7M-2PXD-9TRH').tagName).toBe('CODE');
    expect(screen.getByText(/Si usa una volta sola\./)).toBeInTheDocument();
    expect(screen.getByText('Lo ritrovi in Persone e inviti finché nessuno lo usa.')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Invia per email' }));
    const url = calls(h, 'openExternal')[0]?.args[0] as string;
    expect(url.startsWith('mailto:?subject=')).toBe(true);
    expect(decodeURIComponent(url)).toContain('https://libri.famigliarossi.it/#/setup?code=KQ7M-2PXD-9TRH');
    expect(decodeURIComponent(url)).toContain('Il tuo invito a Bookeeper');
  });

  it('create_owner_validates_and_calls_the_bridge', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/add/vps-1', SCENARIOS['owner-invite']!.data);
    await user.click(await screen.findByRole('button', { name: 'Crea l’account qui' }));
    const dialog = await screen.findByRole('dialog', { name: 'Crea il tuo account' });
    const d = within(dialog);

    // Empty: every field says so, and the bridge is not called.
    await user.click(d.getByRole('button', { name: 'Crea l’account' }));
    expect(d.getAllByText('Scrivilo qui.').length).toBeGreaterThanOrEqual(4);
    expect(calls(h, 'createOwner')).toHaveLength(0);

    await user.type(d.getByLabelText('Nome della libreria'), 'Libreria Rossi');
    await user.type(d.getByLabelText('Il tuo nome'), 'Anna Rossi');
    await user.type(d.getByLabelText('Email'), 'anna.rossi');
    await user.type(d.getByLabelText('Password'), 'corta');
    await user.type(d.getByLabelText('Ripeti la password'), 'altra');
    await user.click(d.getByRole('button', { name: 'Crea l’account' }));
    expect(d.getByText('Scrivi un’email, con la chiocciola.')).toBeInTheDocument();
    expect(d.getByText('Almeno 8 caratteri.')).toBeInTheDocument();
    expect(calls(h, 'createOwner')).toHaveLength(0);

    await user.clear(d.getByLabelText('Email'));
    await user.type(d.getByLabelText('Email'), 'anna@famigliarossi.it');
    await user.clear(d.getByLabelText('Password'));
    await user.type(d.getByLabelText('Password'), 'una-password-lunga');
    await user.click(d.getByRole('button', { name: 'Crea l’account' }));
    expect(d.getByText('Le due password non coincidono.')).toBeInTheDocument();

    await user.clear(d.getByLabelText('Ripeti la password'));
    await user.type(d.getByLabelText('Ripeti la password'), 'una-password-lunga');
    await user.click(d.getByRole('button', { name: 'Crea l’account' }));
    await waitFor(() =>
      expect(calls(h, 'createOwner')[0]?.args).toEqual([
        'vps-1',
        { libraryName: 'Libreria Rossi', displayName: 'Anna Rossi', email: 'anna@famigliarossi.it', password: 'una-password-lunga' },
      ]),
    );
    expect(await screen.findByText('Il tuo account è pronto: Libreria Rossi è la tua libreria.')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('an_invalid_google_key_is_not_saved', async () => {
    const user = userEvent.setup();
    const data = vpsData('sources');
    data.googleKeySave = { status: 'invalid_key', saved: false };
    const h = renderWizard('/add/vps-1', data);
    expect(await screen.findByRole('heading', { name: 'Le fonti dei libri' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Prova e salva' })).toBeDisabled();
    await user.type(screen.getByLabelText('Chiave di Google Books (facoltativa)'), 'AIzaBAD');
    await user.click(screen.getByRole('button', { name: 'Prova e salva' }));
    expect(await screen.findByText('Google dice che questa chiave non vale: non l’ho salvata.')).toBeInTheDocument();
    expect(calls(h, 'googleKeySave')[0]?.args).toEqual(['vps-1', 'AIzaBAD', false]);
    // Nothing was saved, so there is no «Continua»: only «Salta» goes on.
    expect(screen.queryByRole('button', { name: 'Continua' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Come si ottiene una chiave' }));
    expect(calls(h, 'openExternal')[0]?.args).toEqual(['https://developers.google.com/books/docs/v1/using#APIKey']);
  });

  it('asks before saving a key Google could not be asked about', async () => {
    const user = userEvent.setup();
    const data = vpsData('sources');
    data.googleKeySave = { status: 'unreachable', saved: false };
    const h = renderWizard('/add/vps-1', data);
    await user.type(await screen.findByLabelText('Chiave di Google Books (facoltativa)'), 'AIzaOK');
    await user.click(screen.getByRole('button', { name: 'Prova e salva' }));
    expect(await screen.findByText('Non riesco a raggiungere Google per provarla. Salvo lo stesso?')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Salva lo stesso' }));
    await waitFor(() => expect(calls(h, 'googleKeySave').map((c) => c.args[2])).toEqual([false, true]));
  });

  it('resuming_opens_the_saved_step', async () => {
    renderWizard('/add/vps-1', SCENARIOS.address!.data);
    expect(await screen.findByRole('heading', { name: 'Come lo raggiungeranno le app' })).toBeInTheDocument();
    const current = screen.getByRole('listitem', { current: 'step' });
    expect(current).toHaveTextContent('Indirizzo');
    const items = within(screen.getByRole('navigation', { name: 'I passi' })).getAllByRole('listitem');
    expect(items.map((i) => i.textContent?.replace(/^\d/, ''))).toEqual(['Dove', 'Accesso', 'Controlli', 'Indirizzo', 'Installazione', 'Il primo invito', 'Fonti', 'Fatto']);
    // The steps before the saved one are ticked; the others show their number.
    expect(items.map((i) => i.querySelector('svg') !== null)).toEqual([true, true, true, false, false, false, false, false]);
    expect(screen.getByText('Su una VPS · 203.0.113.24')).toBeInTheDocument();
    // «Indietro» works up to the installation.
    expect(screen.getByRole('button', { name: 'Indietro' })).toBeInTheDocument();
  });

  it('has no way back after the installation starts', async () => {
    renderWizard('/add/vps-1', SCENARIOS['owner-invite']!.data);
    await screen.findByRole('heading', { name: 'Il primo invito' });
    expect(screen.queryByRole('button', { name: 'Indietro' })).not.toBeInTheDocument();
  });

  it('turns the local choice off, with its reason, when a server is already at home', async () => {
    renderWizard('/add?place=local', {
      servers: [{ ...halfInstalled({ id: 'casa', name: 'Casa', place: 'local' }, LOCAL_ORDER, 'done'), install: null }],
    });
    expect(await screen.findByRole('radio', { name: /Su questo computer/ })).toBeDisabled();
    expect(screen.getByText('In casa c’è già un server, e se ne può avere uno solo.')).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /Su una VPS/ })).toBeChecked();
    expect(screen.getByLabelText('Nome nell’elenco')).toHaveValue('La mia VPS');
  });

  it('asks the address, the port and the user for a VPS', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/add?place=vps', { newServerId: 'vps-9' });
    const host = await screen.findByLabelText('Indirizzo della VPS');
    expect(screen.getByLabelText('Porta SSH')).toHaveValue('22');
    expect(screen.getByLabelText('Utente')).toHaveValue('root');
    expect(screen.getByRole('button', { name: 'Continua' })).toBeDisabled();
    await user.type(host, '203.0.113.24');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    expect(calls(h, 'installStart')[0]?.args).toEqual(['vps', 'La mia VPS', { host: '203.0.113.24', port: 22, user: 'root' }]);
  });

  it('says the server is not there when the route names an unknown one', async () => {
    renderWizard('/add/nessuno');
    expect(await screen.findByText('Non trovo questo server')).toBeInTheDocument();
  });

  it('install_steps_show_their_facts', async () => {
    renderWizard('/add/vps-1', SCENARIOS.installing!.data);
    expect(await screen.findByText('31 di 41 MB')).toBeInTheDocument();
    expect(screen.getByText('/opt/bookeeper')).toBeInTheDocument();
  });

  it('the_reminder_hides_once_the_invite_is_used', async () => {
    const open = renderWizard('/add/vps-1', vpsData('done'));
    expect(await screen.findByText(/Il primo invito non è ancora stato usato/)).toBeInTheDocument();
    expect(calls(open, 'ownerInvite')[0]?.args).toEqual(['vps-1', false]);
    open.unmount();
    const data = vpsData('done');
    data.errors = { ownerInvite: 'setup_closed' };
    const h = renderWizard('/add/vps-1', data);
    await screen.findByText('Vai al server');
    await waitFor(() => expect(calls(h, 'ownerInvite')).toHaveLength(1));
    expect(screen.queryByText(/Il primo invito non è ancora stato usato/)).not.toBeInTheDocument();
  });

  it('the_dialog_says_the_library_exists_on_setup_closed', async () => {
    const user = userEvent.setup();
    const bridge = createMockBridge({ ...emptyMockData(), ...vpsData('done') });
    const invite = bridge.ownerInvite;
    let first = true;
    bridge.ownerInvite = async (...a) => {
      if (first) {
        first = false;
        return invite(...a);
      }
      throw new AdminError('setup_closed');
    };
    renderWizard('/add/vps-1', {}, bridge);
    await user.click(await screen.findByRole('button', { name: /Mostra/ }));
    expect(await screen.findByText(/La libreria è già stata creata/)).toBeInTheDocument();
    expect(screen.queryByText(/Il primo invito non è ancora stato usato/)).not.toBeInTheDocument();
  });
});
