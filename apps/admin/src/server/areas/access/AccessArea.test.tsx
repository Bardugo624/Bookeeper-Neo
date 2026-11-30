import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import type { AccessInfo, ApiAccount } from '../../../bridge';
import type { MockData } from '../../../bridge/mock';
import { createMockBridge, emptyMockData } from '../../../bridge/mock';
import { casa, rossi } from '../../../list/sample';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { renderRoutes, renderWithBridge } from '../../../shell/testing';
import { AccessArea } from './AccessArea';

const me: ApiAccount = { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' };

const info = (over: Partial<AccessInfo> = {}): AccessInfo => ({
  vps: { host: '203.0.113.24', port: 22, user: 'root' },
  keyFingerprint: 'SHA256:q3VbN8mYk2uLw5RZpA0cX7dTqJ1eHs4gFo9iBnKlT0w',
  keyAlgo: 'ed25519',
  hostKey: { fingerprint: 'SHA256:9fXkR2vLmQ8sNc4YtW1pDh6EoJ3bUaZg7iKxCnVfa1E', seenAt: '2026-11-30T10:00:00Z' },
  refused: false,
  account: me,
  ...over,
});

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname}</output>;
}

const routes = [
  {
    path: '/server/:id/access',
    element: (
      <>
        <AccessArea />
        <Where />
      </>
    ),
  },
  { path: '/server/:id/people', element: <Where /> },
];

const render = (d: Partial<MockData>) => renderRoutes(routes, '/server/rossi/access', { data: d });
const called = (h: { bridge: { calls: Array<{ method: string; args: unknown[] }> } }, method: string) => h.bridge.calls.filter((c) => c.method === method);

describe('AccessArea', () => {
  it('shows the connection of a VPS', async () => {
    render({ servers: [{ ...rossi(), account: me }], access: info() });
    expect(await screen.findByText('Come Bookeeper Admin entra nella VPS')).toBeInTheDocument();
    expect(await screen.findByText('root@203.0.113.24 · porta 22')).toBeInTheDocument();
    expect(screen.getByText(/ed25519 SHA256:q3Vb…T0w · nel portachiavi/)).toBeInTheDocument();
    expect(screen.getByText(/SHA256:9fXk…a1E · vista il 30 novembre/)).toBeInTheDocument();
    expect(screen.queryByText('La VPS ha rifiutato la chiave di questo computer')).not.toBeInTheDocument();
  });

  it('refused_key_offers_password_and_key_file', async () => {
    const bridge = createMockBridge({ ...emptyMockData(), servers: [{ ...rossi(), account: me }], access: info({ refused: true }) });
    bridge.pickKeyFile = async () => '/home/marta/.ssh/id_rossi';
    const h = renderWithBridge(<RouterProvider router={createMemoryRouter(routes, { initialEntries: ['/server/rossi/access'] })} />, { bridge });
    expect(await screen.findByText('La VPS ha rifiutato la chiave di questo computer')).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Entra con la password e rimetti la chiave' }));
    const dialog = await screen.findByRole('dialog', { name: 'Rimetti la chiave' });
    await userEvent.type(within(dialog).getByLabelText('Password'), 'la-mia-password');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Entra e rimetti la chiave' }));
    await waitFor(() => expect(called(h, 'sshReinstallKey')[0]?.args).toEqual(['rossi', 'la-mia-password']));
    expect(await within(dialog).findByText('Fatto: la chiave è di nuovo sulla VPS.')).toBeInTheDocument();
    await userEvent.click(within(dialog).getAllByRole('button', { name: 'Chiudi' }).at(-1)!);

    await userEvent.click(screen.getByRole('button', { name: 'Usa un’altra chiave' }));
    await waitFor(() => expect(called(h, 'sshUseKeyFile')[0]?.args).toEqual(['rossi', '/home/marta/.ssh/id_rossi', null]));
  });

  it('asks the passphrase of a key file that needs one', async () => {
    const bridge = createMockBridge({ ...emptyMockData(), servers: [{ ...rossi(), account: me }], access: info({ refused: true }) });
    bridge.pickKeyFile = async () => '/k';
    let attempts = 0;
    bridge.sshUseKeyFile = async (_id, _path, phrase) => {
      attempts += 1;
      if (phrase === null) throw { code: 'ssh_key_passphrase', detail: null };
    };
    renderWithBridge(<RouterProvider router={createMemoryRouter(routes, { initialEntries: ['/server/rossi/access'] })} />, { bridge });
    await userEvent.click(await screen.findByRole('button', { name: 'Usa un’altra chiave' }));
    const dialog = await screen.findByRole('dialog', { name: 'Frase della chiave' });
    await userEvent.type(within(dialog).getByLabelText('Frase della chiave'), 'frase');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Usa la chiave' }));
    await waitFor(() => expect(attempts).toBe(2));
  });

  it('a_wrong_passphrase_shows_in_the_dialog', async () => {
    const bridge = createMockBridge({ ...emptyMockData(), servers: [{ ...rossi(), account: me }], access: info({ refused: true }) });
    bridge.pickKeyFile = async () => '/k';
    bridge.sshUseKeyFile = async () => {
      throw { code: 'ssh_key_passphrase', detail: null };
    };
    renderWithBridge(<RouterProvider router={createMemoryRouter(routes, { initialEntries: ['/server/rossi/access'] })} />, { bridge });
    await userEvent.click(await screen.findByRole('button', { name: 'Usa un’altra chiave' }));
    const dialog = await screen.findByRole('dialog', { name: 'Frase della chiave' });
    expect(within(dialog).queryByText(/quella che hai scritto non è giusta/)).not.toBeInTheDocument();
    await userEvent.type(within(dialog).getByLabelText('Frase della chiave'), 'sbagliata');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Usa la chiave' }));
    expect(await within(dialog).findByText(/quella che hai scritto non è giusta/)).toBeInTheDocument();
  });

  it('rotate_key_shows_the_steps', async () => {
    const at = (step: 'generate' | 'addKey' | 'testKey' | 'removeKey', state: 'running' | 'done') => ({
      type: 'progress' as const,
      event: { serverId: 'rossi', op: 'rotateKey' as const, step, state, fraction: null, bytes: null },
    });
    const h = render({
      servers: [{ ...rossi(), account: me }],
      access: info(),
      scripts: {
        sshRotateKey: {
          events: [at('generate', 'done'), at('addKey', 'done'), at('testKey', 'done'), at('removeKey', 'done')],
          outcome: { ok: true },
        },
      },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Cambia chiave' }));
    const dialog = await screen.findByRole('dialog', { name: 'Cambiare la chiave?' });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cambia la chiave' }));
    await waitFor(() => expect(called(h, 'sshRotateKey')).toHaveLength(1));
    for (const label of ['Preparo una chiave nuova', 'Metto la chiave nuova sulla VPS', 'Provo la chiave nuova', 'Tolgo la chiave vecchia']) {
      expect(await within(dialog).findByText(label)).toBeInTheDocument();
    }
    expect(await within(dialog).findByText('Fatto: da ora Admin entra con la chiave nuova.')).toBeInTheDocument();
    expect(within(dialog).getByRole('button', { name: 'Dettagli tecnici' })).toBeInTheDocument();
  });

  it('says why rotating the key failed', async () => {
    render({
      servers: [{ ...rossi(), account: me }],
      access: info(),
      scripts: { sshRotateKey: { events: [], outcome: { ok: false, error: 'ssh_unreachable', step: 'addKey', rolledBack: true, detail: null } } },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Cambia chiave' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Cambia la chiave' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('Non riesco a collegarmi alla VPS');
  });

  it('logout_and_sign_in', async () => {
    const h = render({ servers: [{ ...rossi(), account: me }], access: info() });
    expect(await screen.findByText('Entri come Marta Rossi (Proprietario)')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Esci' }));
    const dialog = await screen.findByRole('dialog', { name: 'Uscire dall’account?' });
    await userEvent.click(within(dialog).getByRole('button', { name: 'Esci' }));
    await waitFor(() => expect(called(h, 'apiLogout')).toHaveLength(1));
    await userEvent.click(await screen.findByRole('button', { name: 'Accedi' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/server/rossi/people');
  });

  it('at_home_there_is_no_ssh_block', async () => {
    renderRoutes(routes, '/server/casa/access', {
      data: { servers: [{ ...casa(), account: me }], access: info({ vps: null, keyFingerprint: null, keyAlgo: null, hostKey: null }) },
    });
    expect(await screen.findByText('Come Bookeeper Admin entra nel server')).toBeInTheDocument();
    expect(await screen.findByText('Entri come Marta Rossi (Proprietario)')).toBeInTheDocument();
    expect(screen.queryByText('Collegamento')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Cambia chiave' })).not.toBeInTheDocument();
  });
});
