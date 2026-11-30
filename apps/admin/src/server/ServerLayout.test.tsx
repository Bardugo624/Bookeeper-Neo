import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import { rossiFacts, rossiServer, rossiStatus } from '../bridge/scenarios/overview';
import { renderRoutes } from '../shell/testing';
import { ServerLayout } from './ServerLayout';

function Where() {
  return <output data-testid="where">{useLocation().pathname}</output>;
}

const routes = [
  {
    path: '/server/:id',
    element: <ServerLayout />,
    children: [
      { path: 'overview', element: <p>La panoramica</p> },
      { path: 'updates', element: <p>Gli aggiornamenti</p> },
      { path: 'settings', element: <p>Le impostazioni</p> },
    ],
  },
  { path: '*', element: <Where /> },
];

const withProblems = () =>
  rossiServer({
    status: rossiStatus({
      tone: 'warn',
      problems: [
        { id: 'certExpiring', params: { days: 6 }, action: 'retryRenewal' },
        { id: 'googleQuota', params: {}, action: 'changeGoogleKey' },
      ],
      facts: rossiFacts({ google: 'quota' }),
      update: { version: '2.5.1' },
    }),
  });

describe('ServerLayout', () => {
  it('names the server, says where it is, and lists the seven areas and the settings', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [rossiServer()] } });
    expect(await screen.findByText('Libreria Rossi')).toBeInTheDocument();
    expect(screen.getByText('libri.famigliarossi.it')).toBeInTheDocument();
    const nav = screen.getByRole('navigation', { name: 'Sezioni del server' });
    const names = within(nav)
      .getAllByRole('link')
      .map((a) => a.textContent);
    expect(names).toEqual(['Panoramica', 'Aggiornamenti', 'Persone e inviti', 'Chiavi delle fonti', 'Dominio e HTTPS', 'Accesso', 'Log']);
    expect(screen.getByRole('link', { name: 'Impostazioni del server' })).toHaveAttribute('href', '/server/rossi/settings');
    expect(screen.getByRole('link', { name: 'Chiavi delle fonti' })).toHaveAttribute('href', '/server/rossi/keys');
  });

  it('has no Settings of Admin inside a server, and the bar carries the window controls', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [rossiServer()] } });
    await screen.findByText('Libreria Rossi');
    expect(screen.queryByRole('button', { name: 'Impostazioni' })).not.toBeInTheDocument();
    for (const name of ['Riduci', 'Ingrandisci', 'Chiudi']) expect(screen.getByRole('button', { name })).toBeInTheDocument();
    expect(document.querySelector('[data-tauri-drag-region]:not(aside)')).toBeInTheDocument();
  });

  it('marks the item of the page the person is on, and moves the mark when they go elsewhere', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [rossiServer()] } });
    expect(await screen.findByRole('link', { name: 'Panoramica' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByRole('link', { name: 'Aggiornamenti' })).not.toHaveAttribute('aria-current');
    await userEvent.click(screen.getByRole('link', { name: 'Aggiornamenti' }));
    expect(screen.getByRole('link', { name: 'Aggiornamenti' })).toHaveAttribute('aria-current', 'page');
    expect(screen.getByText('Gli aggiornamenti')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('link', { name: 'Impostazioni del server' }));
    expect(screen.getByRole('link', { name: 'Impostazioni del server' })).toHaveAttribute('aria-current', 'page');
  });

  it('counts the problems on the overview and dots the items that have one', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [withProblems()] } });
    const overview = await screen.findByRole('link', { name: /Panoramica/ });
    expect(overview).toHaveTextContent('2');
    expect(within(overview).getByText('2 cose da sistemare')).toBeInTheDocument();
    expect(within(screen.getByRole('link', { name: /Dominio e HTTPS/ })).getByText('Ha un problema')).toBeInTheDocument();
    expect(within(screen.getByRole('link', { name: /Chiavi delle fonti/ })).getByText('Ha un problema')).toBeInTheDocument();
    expect(within(screen.getByRole('link', { name: /Aggiornamenti/ })).getByText('C’è una versione nuova')).toBeInTheDocument();
    expect(within(screen.getByRole('link', { name: /Accesso/ })).queryByText('Ha un problema')).not.toBeInTheDocument();
    expect(within(screen.getByRole('link', { name: /Log/ })).queryByText('Ha un problema')).not.toBeInTheDocument();
  });

  it('shows no mark on a server in order', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [rossiServer()] } });
    await screen.findByRole('link', { name: 'Panoramica' });
    expect(screen.queryByText('Ha un problema')).not.toBeInTheDocument();
    expect(screen.queryByText('C’è una versione nuova')).not.toBeInTheDocument();
  });

  it('leads back to the list from «Tutti i server»', async () => {
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [rossiServer()] } });
    await userEvent.click(await screen.findByRole('link', { name: 'Tutti i server' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/');
  });

  it('says when the server was checked', async () => {
    const server = rossiServer({ status: rossiStatus({ checkedAt: new Date(2026, 10, 30, 21, 14).toISOString() }) });
    renderRoutes(routes, '/server/rossi/overview', { data: { servers: [server] } });
    expect(await screen.findByText('Controllato alle 21:14')).toBeInTheDocument();
  });

  it('goes back to the list when the server is not there', async () => {
    renderRoutes(routes, '/server/nessuno/overview', { data: { servers: [rossiServer()] } });
    expect(await screen.findByTestId('where')).toHaveTextContent('/');
  });
});
