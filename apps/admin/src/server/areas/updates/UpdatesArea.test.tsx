import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import type { MockData, MockScript } from '../../../bridge';
import { scenario as rolledBackScenario } from '../../../bridge/scenarios/rolled-back';
import { scenario as updatingScenario } from '../../../bridge/scenarios/updating';
import { daysAgo, failedUpdateEvents, rossiFacts, rossiRelease, rossiServer, rossiStatus, ROSSI_ID } from '../../../bridge/scenarios/overview';
import { renderRoutes } from '../../../shell/testing';
import { UpdatesArea } from './UpdatesArea';

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname + l.search}</output>;
}

const routes = [{ path: '/server/:id/*', element: (<><UpdatesArea /><Where /></>) }];
const at = `/server/${ROSSI_ID}/updates`;

const withUpdate = (): Partial<MockData> => ({
  servers: [rossiServer({ status: rossiStatus({ update: { version: '2.5.1' } }) })],
  release: rossiRelease(),
  history: [],
});

const step = (s: 'download' | 'verify' | 'snapshot' | 'switch' | 'health', state: 'running' | 'done' | 'failed') => ({
  type: 'progress' as const,
  event: { serverId: ROSSI_ID, op: 'update' as const, step: s, state, fraction: null, bytes: null },
});

describe('UpdatesArea', () => {
  it('says the version and the channel, and offers the new version', async () => {
    renderRoutes(routes, at, { data: withUpdate() });
    expect(await screen.findByText('Versione 2.5.0 · canale stabile')).toBeInTheDocument();
    expect(await screen.findByRole('heading', { name: 'Versione 2.5.1' })).toBeInTheDocument();
    expect(screen.getByText('Correzioni alla ricerca ISBN.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Aggiorna alla 2.5.1' })).toBeInTheDocument();
  });

  it('says when the server is up to date', async () => {
    renderRoutes(routes, at, { data: { servers: [rossiServer()], release: { current: '2.5.0', latest: null, channel: 'stable' } } });
    expect(await screen.findByRole('heading', { name: 'Il server è aggiornato' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Aggiorna alla/ })).not.toBeInTheDocument();
  });

  it('asks to confirm in a normal dialog, with no red, and starts nothing before the button', async () => {
    const { bridge } = renderRoutes(routes, at, { data: withUpdate() });
    await userEvent.click(await screen.findByRole('button', { name: 'Aggiorna alla 2.5.1' }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText('Il server resta spento per circa un minuto. Prima faccio una copia del database.')).toBeInTheDocument();
    expect(dialog.className).not.toMatch(/danger/);
    expect(within(dialog).getByRole('button', { name: 'Aggiorna' }).className).not.toMatch(/danger/);
    expect(bridge.calls.some((c) => c.method === 'updateRun')).toBe(false);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Annulla' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(bridge.calls.some((c) => c.method === 'updateRun')).toBe(false);
  });

  it('opens the confirmation by itself for `?confirm=<version>`', async () => {
    renderRoutes(routes, `${at}?confirm=2.5.1`, { data: withUpdate() });
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('heading', { name: 'Aggiorno alla 2.5.1?' })).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Annulla' }));
    await waitFor(() => expect(screen.getByTestId('where')).not.toHaveTextContent('confirm'));
  });

  it('runs the update and says it worked', async () => {
    const script: MockScript = {
      events: [step('download', 'done'), step('verify', 'done'), step('snapshot', 'done'), step('switch', 'done'), step('health', 'done')],
      outcome: { ok: true },
    };
    const { bridge } = renderRoutes(routes, `${at}?confirm=2.5.1`, { data: { ...withUpdate(), scripts: { updateRun: script } } });
    await userEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Aggiorna' }));
    expect(await screen.findByRole('heading', { name: 'Aggiornato alla 2.5.1' })).toBeInTheDocument();
    expect(bridge.calls.find((c) => c.method === 'updateRun')?.args).toEqual([ROSSI_ID, '2.5.1']);
  });

  it('shows the five steps, and the technical details, while it runs', async () => {
    renderRoutes(routes, at, { data: updatingScenario.data });
    expect(await screen.findByRole('heading', { name: 'Aggiorno alla 2.5.1' })).toBeInTheDocument();
    const list = screen.getByRole('list');
    expect(within(list).getAllByRole('listitem').map((li) => li.textContent)).toEqual([
      'Scarico',
      'Controllo',
      'Faccio una copia del database',
      'Avvio il server nuovo',
      'Controllo che risponda',
    ]);
    expect(screen.getByRole('button', { name: 'Dettagli tecnici' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Aggiorna alla/ })).not.toBeInTheDocument();
  });

  it('says an update was cancelled, with «Riprova» and «Copia il rapporto», and the details open', async () => {
    const { progress, tech } = failedUpdateEvents();
    const script: MockScript = {
      events: [...progress.map((event) => ({ type: 'progress' as const, event })), ...tech.map((event) => ({ type: 'tech' as const, event }))],
      outcome: { ok: false, error: 'health_timeout', step: 'health', rolledBack: true, detail: null },
    };
    const { bridge } = renderRoutes(routes, `${at}?confirm=2.5.1`, { data: { ...withUpdate(), scripts: { updateRun: script } } });
    await userEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Aggiorna' }));
    expect(await screen.findByRole('heading', { name: 'L’aggiornamento alla 2.5.1 non è riuscito' })).toBeInTheDocument();
    expect(
      screen.getByText('Il server nuovo non ha risposto entro 90 secondi. Sono tornato alla 2.5.0 con il database di prima: non hai perso niente.'),
    ).toBeInTheDocument();
    expect(screen.getByText(/migration 0009 failed/)).toBeInTheDocument();

    await userEvent.click(screen.getByRole('button', { name: 'Copia il rapporto' }));
    const copied = bridge.calls.find((c) => c.method === 'copyText')?.args[0] as string;
    expect(copied).toContain('L’aggiornamento alla 2.5.1 non è riuscito');
    expect(copied).toContain('✗ health: nessuna risposta in 90 s');

    await userEvent.click(screen.getByRole('button', { name: 'Riprova' }));
    expect(within(await screen.findByRole('dialog')).getByRole('heading', { name: 'Aggiorno alla 2.5.1?' })).toBeInTheDocument();
  });

  it('shows the last cancelled update from the status, as the sketch does', async () => {
    renderRoutes(routes, at, { data: rolledBackScenario.data });
    // The mock plays the events of the failed run after the page has opened: wait for the last line.
    expect(await screen.findByText(/ripristinati il database e l’immagine 2\.5\.0/)).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'L’aggiornamento alla 2.5.1 non è riuscito' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Riprova' })).toBeInTheDocument();
  });

  it('says when the way back failed, and tries it again with «Riprova il ritorno»', async () => {
    const status = rossiStatus({
      tone: 'warn',
      headline: { key: 'rollbackFailed', params: { version: '2.5.0' } },
      problems: [{ id: 'rollbackFailed', params: { version: '2.5.0' }, action: 'retryRollback' }],
      facts: rossiFacts(),
      update: { version: '2.5.1' },
    });
    const { bridge } = renderRoutes(routes, at, { data: { servers: [rossiServer({ status })], release: rossiRelease() } });
    expect(await screen.findByRole('heading', { name: 'Non sono riuscito a tornare alla 2.5.0' })).toBeInTheDocument();
    expect(screen.getByText('Il server è spento. La copia del database è al sicuro sul server, nella cartella snapshots.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Dettagli tecnici' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Riprova il ritorno' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'rollbackRetry')).toBe(true));
    expect(await screen.findByRole('heading', { name: 'Sono tornato alla 2.5.0' })).toBeInTheDocument();
  });

  it('lists the last updates with their result, the date and how long they took', async () => {
    renderRoutes(routes, at, {
      data: {
        ...withUpdate(),
        history: [
          { at: daysAgo(3, 18, 30), from: '2.4.0', to: '2.4.1', result: 'ok', seconds: 61 },
          { at: daysAgo(4, 18, 30), from: '2.3.9', to: '2.4.0', result: 'rolledBack', seconds: 190 },
          { at: daysAgo(5, 18, 30), from: null, to: '2.3.9', result: 'external', seconds: null },
        ],
      },
    });
    expect(await screen.findByText('Ultimi aggiornamenti')).toBeInTheDocument();
    expect(screen.getByText('riuscito')).toBeInTheDocument();
    expect(screen.getByText('annullato')).toBeInTheDocument();
    expect(screen.getByText('aggiornato fuori da Admin')).toBeInTheDocument();
    expect(screen.getByText('2.4.0 → 2.4.1')).toBeInTheDocument();
    expect(screen.getByText(/ · 3 minuti$/)).toBeInTheDocument();
  });

  it('changes the channel of the server', async () => {
    const { bridge } = renderRoutes(routes, at, { data: withUpdate() });
    await userEvent.click(await screen.findByRole('combobox', { name: 'Canale' }));
    await userEvent.click(await screen.findByRole('option', { name: 'Beta' }));
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'serverSetChannel')?.args).toEqual([ROSSI_ID, 'beta']));
    expect(await screen.findByText('Versione 2.5.0 · canale beta')).toBeInTheDocument();
  });
});
