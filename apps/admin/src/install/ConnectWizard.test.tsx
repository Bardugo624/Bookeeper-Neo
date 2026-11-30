import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { SCENARIOS } from '../bridge/mock';
import { vpsData } from './fixtures';
import { renderWizard } from './harness';

const calls = (h: { bridge: { calls: Array<{ method: string; args: unknown[] }> } }, method: string) =>
  h.bridge.calls.filter((c) => c.method === method);

describe('ConnectWizard', () => {
  it('a_found_server_is_connected', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/connect/vps-1', SCENARIOS.adopt!.data);
    expect(
      await screen.findByText(
        'Ho trovato Bookeeper 2.5.0 in /opt/bookeeper (servizio bookeeper, immagine bookeeper-server:deploy), dietro un server web che non gestisco.',
      ),
    ).toBeInTheDocument();
    // The facts, in a description list.
    const facts = screen.getByText('Cartella').closest('dl') as HTMLElement;
    expect(within(facts).getByText('/opt/bookeeper')).toBeInTheDocument();
    expect(within(facts).getByText('bookeeper-server:deploy')).toBeInTheDocument();
    expect(within(facts).getByText('La legge dal file .env')).toBeInTheDocument();
    expect(screen.getByRole('listitem', { current: 'step' })).toHaveTextContent('Ho trovato');

    await user.click(screen.getByRole('button', { name: 'Collega' }));
    expect(calls(h, 'adoptConfirm')[0]?.args).toEqual(['vps-1']);
    expect(await screen.findByRole('heading', { name: 'Il server è collegato' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Accedi per le persone e gli inviti' }));
    await waitFor(() => expect(screen.getByTestId('where')).toHaveTextContent('/server/vps-1/people'));
  });

  it('nothing_found_offers_install', async () => {
    const user = userEvent.setup();
    const data = vpsData('checks', { address: null });
    data.installChecks = { place: 'vps', os: 'Ubuntu 24.04', arch: 'amd64', canInstallDocker: false, items: [{ id: 'docker', state: 'ok', params: {}, fix: null }] };
    const h = renderWizard('/connect/vps-1', data);
    expect(await screen.findByRole('heading', { name: 'Qui non c’è un Bookeeper' })).toBeInTheDocument();
    expect(calls(h, 'adoptConfirm')).toHaveLength(0);
    await user.click(screen.getByRole('button', { name: 'Installalo' }));
    // The installation goes on from the checks, on the same server.
    expect(await screen.findByRole('heading', { name: 'Controllo la VPS' })).toBeInTheDocument();
  });

  it('asks where, then the access, before looking', async () => {
    const user = userEvent.setup();
    const h = renderWizard('/connect?place=vps', { newServerId: 'vps-9' });
    expect(await screen.findByRole('heading', { name: 'Dov’è il server?' })).toBeInTheDocument();
    // The title of the page for screen readers, and the one of the side column.
    expect(screen.getAllByText('Collega un server')).toHaveLength(2);
    await user.type(screen.getByLabelText('Indirizzo della VPS'), '203.0.113.24');
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    expect(calls(h, 'installStart')[0]?.args[0]).toBe('vps');
    expect(await screen.findByRole('heading', { name: 'Come entro la prima volta?' })).toBeInTheDocument();
    const steps = within(screen.getByRole('navigation', { name: 'I passi' })).getAllByRole('listitem');
    expect(steps.map((i) => i.textContent?.replace(/^\d/, ''))).toEqual(['Dove', 'Accesso', 'Ho trovato', 'Fatto']);
  });
});
