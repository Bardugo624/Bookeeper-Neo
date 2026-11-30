import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import { failedUpdateEvents, inDays, rossiFacts, rossiJournal, rossiRelease, rossiServer, rossiStatus, ROSSI_ID } from '../../../bridge/scenarios/overview';
import { renderRoutes } from '../../../shell/testing';
import { OverviewArea } from './OverviewArea';

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname + l.search}</output>;
}

const routes = [{ path: '*', element: (<><OverviewArea /><Where /></>) }];
const at = '/server/rossi/overview';
// `useServer` reads the `:id` of the route.
const wrapped = [{ path: '/server/:id/*', element: (<><OverviewArea /><Where /></>) }, ...routes];

const twoProblems = () =>
  rossiServer({
    status: rossiStatus({
      tone: 'warn',
      headline: { key: 'certExpiring', params: { days: 6 } },
      problems: [
        { id: 'certExpiring', params: { days: 6 }, action: 'retryRenewal' },
        { id: 'googleQuota', params: {}, action: 'changeGoogleKey' },
      ],
      facts: rossiFacts({ httpsUntil: inDays(6), google: 'quota' }),
      update: { version: '2.5.1' },
    }),
    journal: rossiJournal(),
  });

describe('OverviewArea', () => {
  it('lists the problems in order, each with its action, the first one primary', async () => {
    renderRoutes(wrapped, at, { data: { servers: [twoProblems()], release: rossiRelease() } });
    expect(await screen.findByText('Due cose da sistemare · il resto va bene')).toBeInTheDocument();
    const rows = screen.getAllByRole('article');
    expect(rows.map((r) => within(r).getByRole('heading').textContent)).toEqual([
      'Il certificato sta per scadere',
      'Google Books ha finito la quota',
    ]);
    const first = within(rows[0]!).getByRole('button', { name: 'Riprova il rinnovo' });
    expect(first.className).toMatch(/primary/);
    expect(within(rows[0]!).getByRole('button', { name: 'Cosa controllare' })).toBeInTheDocument();
    const second = within(rows[1]!).getByRole('button', { name: 'Cambia la chiave' });
    expect(second.className).not.toMatch(/primary/);
  });

  it('leads each action to its page', async () => {
    renderRoutes(wrapped, at, { data: { servers: [twoProblems()], release: rossiRelease() } });
    await userEvent.click(await screen.findByRole('button', { name: 'Cambia la chiave' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/server/rossi/keys');
  });

  it('offers the new version with its notes and «Aggiorna», which asks to confirm', async () => {
    renderRoutes(wrapped, at, { data: { servers: [twoProblems()], release: rossiRelease() } });
    expect(await screen.findByText('C’è la versione 2.5.1')).toBeInTheDocument();
    expect(await screen.findByText(/Correzioni alla ricerca ISBN\./)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Aggiorna' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/server/rossi/updates?confirm=2.5.1');
  });

  it('lists the last actions with their result', async () => {
    renderRoutes(wrapped, at, { data: { servers: [twoProblems()], release: rossiRelease() } });
    expect(await screen.findByText('Ultime azioni')).toBeInTheDocument();
    expect(screen.getByText('annullato')).toBeInTheDocument();
    expect(screen.getByText('Aggiornamento annullato: tornato alla 2.5.0')).toBeInTheDocument();
    expect(screen.getByText('Aggiornato alla 2.5.0')).toBeInTheDocument();
  });

  it('says how the rest is, and leaves out a row with no data', async () => {
    const server = rossiServer({
      status: rossiStatus({ facts: rossiFacts({ people: null, ssh: null, httpsUntil: null }) }),
    });
    renderRoutes(wrapped, at, { data: { servers: [server] } });
    expect(await screen.findByText('acceso da 3 giorni · 2.5.0')).toBeInTheDocument();
    expect(screen.getByText('395 GB liberi su 480')).toBeInTheDocument();
    expect(screen.getByText('Attiva')).toBeInTheDocument();
    expect(screen.getByText('https://libri.famigliarossi.it')).toBeInTheDocument();
    expect(screen.queryByText('Persone')).not.toBeInTheDocument();
    expect(screen.queryByText('Accesso SSH')).not.toBeInTheDocument();
    expect(screen.queryByText('HTTPS')).not.toBeInTheDocument();
  });

  it('shows the people, the key and the invitations when it knows them', async () => {
    renderRoutes(wrapped, at, { data: { servers: [rossiServer()] } });
    expect(await screen.findByText('4 persone · un invito in attesa')).toBeInTheDocument();
    expect(screen.getByText('chiave di questo computer')).toBeInTheDocument();
  });

  it('says «Va tutto bene» when there is nothing to fix', async () => {
    renderRoutes(wrapped, at, { data: { servers: [rossiServer()] } });
    expect(await screen.findByText('Va tutto bene')).toBeInTheDocument();
    expect(screen.getByRole('heading', { level: 2, name: 'Tutto va bene' })).toBeInTheDocument();
    expect(screen.queryByText('Da sistemare')).not.toBeInTheDocument();
    expect(screen.queryByText('Novità')).not.toBeInTheDocument();
  });

  it('checks the server again with «Ricontrolla»', async () => {
    const { bridge } = renderRoutes(wrapped, at, { data: { servers: [rossiServer()] } });
    const button = await screen.findByRole('button', { name: 'Ricontrolla' });
    const checks = () => bridge.calls.filter((c) => c.method === 'serverCheck').length;
    const before = checks();
    await userEvent.click(button);
    expect(checks()).toBe(before + 1);
  });

  it('shows the steps and the technical details of an operation that runs', async () => {
    const { progress, tech } = failedUpdateEvents();
    const running = progress.slice(0, 3).map((e, i) => ({ ...e, state: i < 2 ? ('done' as const) : ('running' as const) }));
    renderRoutes(wrapped, at, {
      data: {
        servers: [rossiServer({ status: rossiStatus({ tone: 'work', headline: { key: 'working', params: { op: 'update', version: '2.5.1' } } }) })],
        live: [...running.map((event) => ({ type: 'progress' as const, event })), { type: 'tech' as const, event: tech[0]! }],
      },
    });
    expect(await screen.findByRole('heading', { name: 'Aggiorno alla 2.5.1' })).toBeInTheDocument();
    expect(screen.getByText('Faccio una copia del database')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Dettagli tecnici' })).toBeInTheDocument();
    expect(ROSSI_ID).toBe('rossi');
  });
});
