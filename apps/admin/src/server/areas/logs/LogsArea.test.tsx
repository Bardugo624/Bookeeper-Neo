import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { describe, expect, it } from 'vitest';
import { BridgeProvider } from '../../../bridge/hooks';
import { createMockBridge } from '../../../bridge/mock';
import { scenario } from '../../../bridge/scenarios/logs';
import { rossiServer, ROSSI_ID } from '../../../bridge/scenarios/overview';
import { LocaleProvider } from '../../../shell/i18n';
import { LogsArea } from './LogsArea';

function open(over: { save?: string | null; adopted?: boolean } = {}) {
  const data = scenario.data;
  if (over.adopted) data.servers = [rossiServer({ address: { kind: 'external', publicUrl: 'https://libri.famigliarossi.it' } })];
  const bridge = createMockBridge(data);
  if (over.save !== undefined) bridge.pickSavePath = async () => over.save ?? null;
  const router = createMemoryRouter([{ path: '/server/:id/*', element: <LogsArea /> }], { initialEntries: [`/server/${ROSSI_ID}/logs`] });
  render(
    <LocaleProvider locale="it">
      <BridgeProvider bridge={bridge}>
        <RouterProvider router={router} />
      </BridgeProvider>
    </LocaleProvider>,
  );
  return bridge;
}

const log = () => screen.getByRole('log', { name: 'Log' });
const rows = () => within(log()).getAllByText(/INFO|WARN|ERROR/);

describe('LogsArea', () => {
  it('shows the title, the lines and the note about what the log leaves out', async () => {
    open();
    expect(await screen.findByRole('heading', { level: 1, name: 'Log' })).toBeInTheDocument();
    expect(screen.getByText('Server e Caddy · ultime 24 ore')).toBeInTheDocument();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    expect(rows()).toHaveLength(8);
    expect(within(log()).getByText(/caddy · acme: challenge failed/)).toBeInTheDocument();
    expect(screen.getByText('Il log non contiene chiavi, password o codici d’invito: li tolgo prima di mostrarlo.')).toBeInTheDocument();
  });

  it('marks warnings and errors without red: the errors are bold', async () => {
    open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    expect(within(log()).getByText('WARN').closest('[data-level]')).toHaveAttribute('data-level', 'warn');
    expect(within(log()).getByText('ERROR').closest('[data-level]')).toHaveAttribute('data-level', 'error');
  });

  it('keeps only warnings and errors with «Avvisi ed errori»', async () => {
    open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    await userEvent.click(screen.getByRole('tab', { name: 'Avvisi ed errori' }));
    expect(rows().map((r) => r.textContent)).toEqual(['WARN', 'ERROR']);
    await userEvent.click(screen.getByRole('tab', { name: 'Tutto' }));
    expect(rows()).toHaveLength(8);
  });

  it('pressing_a_pressed_filter_turns_it_off', async () => {
    open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    const server = () => screen.getByRole('button', { name: 'Server' });
    const caddy = () => screen.getByRole('button', { name: 'Caddy' });
    expect(server()).toHaveAttribute('aria-pressed', 'true');
    expect(caddy()).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(caddy());
    expect(rows()).toHaveLength(6);
    expect(caddy()).toHaveAttribute('aria-pressed', 'false');
    expect(server()).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(caddy());
    expect(rows()).toHaveLength(8);
    expect(caddy()).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(server());
    expect(rows()).toHaveLength(2);
    expect(server()).toHaveAttribute('aria-pressed', 'false');
    expect(caddy()).toHaveAttribute('aria-pressed', 'true');
  });

  it('the_last_filter_stays_on', async () => {
    open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    const server = () => screen.getByRole('button', { name: 'Server' });
    const caddy = () => screen.getByRole('button', { name: 'Caddy' });
    await userEvent.click(caddy());
    await userEvent.click(server());
    expect(server()).toHaveAttribute('aria-pressed', 'true');
    expect(caddy()).toHaveAttribute('aria-pressed', 'false');
    expect(rows()).toHaveLength(6);
  });

  it('has no Caddy filter when Caddy is not Admin’s', async () => {
    open({ adopted: true });
    await screen.findByText(/GET \/api\/v1\/health 200/);
    expect(screen.queryByRole('button', { name: 'Caddy' })).not.toBeInTheDocument();
    expect(screen.getByText('Server · ultime 24 ore')).toBeInTheDocument();
  });

  it('searches the text of the lines', async () => {
    open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    await userEvent.type(screen.getByRole('searchbox', { name: 'Cerca nel log' }), 'quota');
    expect(rows()).toHaveLength(1);
    expect(within(log()).getByText(/quota exceeded/)).toBeInTheDocument();
    await userEvent.clear(screen.getByRole('searchbox', { name: 'Cerca nel log' }));
    await userEvent.type(screen.getByRole('searchbox', { name: 'Cerca nel log' }), 'zzz');
    expect(screen.getByText('Nessuna riga da mostrare.')).toBeInTheDocument();
  });

  it('copies the lines that are shown', async () => {
    const bridge = open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    await userEvent.click(screen.getByRole('tab', { name: 'Avvisi ed errori' }));
    await userEvent.click(screen.getByRole('button', { name: 'Copia' }));
    const text = bridge.calls.find((c) => c.method === 'copyText')?.args[0] as string;
    expect(text.split('\n')).toHaveLength(2);
    expect(text).toMatch(/^21:05:13 WARN lookup google/);
    expect(text).toContain('ERROR caddy · acme: challenge failed');
    expect(await screen.findByRole('button', { name: 'Copiato' })).toBeInTheDocument();
  });

  it('saves to the file the person picks, and to none if they pick none', async () => {
    const none = open();
    await screen.findByText(/GET \/api\/v1\/health 200/);
    await userEvent.click(screen.getByRole('button', { name: 'Salva in un file' }));
    await waitFor(() => expect(none.calls.some((c) => c.method === 'pickSavePath')).toBe(true));
    expect(none.calls.some((c) => c.method === 'logsSave')).toBe(false);
  });

  it('calls logsSave with the picked path', async () => {
    const bridge = open({ save: 'C:\\log.txt' });
    await screen.findByText(/GET \/api\/v1\/health 200/);
    await userEvent.click(screen.getByRole('button', { name: 'Salva in un file' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'logsSave')?.args).toEqual([ROSSI_ID, 'C:\\log.txt']));
    expect(await screen.findByRole('button', { name: 'Salvato' })).toBeInTheDocument();
  });

  it('says when the log cannot be read', async () => {
    const data = { ...scenario.data, errors: { logsFetch: 'ssh_unreachable' as const } };
    const bridge = createMockBridge(data);
    const router = createMemoryRouter([{ path: '/server/:id/*', element: <LogsArea /> }], { initialEntries: [`/server/${ROSSI_ID}/logs`] });
    render(
      <LocaleProvider locale="it">
        <BridgeProvider bridge={bridge}>
          <RouterProvider router={router} />
        </BridgeProvider>
      </LocaleProvider>,
    );
    expect(await screen.findByRole('alert')).toHaveTextContent('Non riesco a leggere il log');
  });
});
