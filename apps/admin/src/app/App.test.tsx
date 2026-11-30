import { render, screen } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { describe, expect, it } from 'vitest';
import { BridgeProvider } from '../bridge';
import { createMockBridge, emptyMockData } from '../bridge/mock';
import { rossiServer } from '../bridge/scenarios/overview';
import { LocaleProvider } from '../shell/i18n';
import { TooltipProvider } from '@bookeeper/ui/overlays';
import { App, routes } from './App';

function at(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <LocaleProvider locale="it">
      <BridgeProvider bridge={createMockBridge({ ...emptyMockData(), servers: [rossiServer({ id: 'x' })] })}>
        <TooltipProvider>
          <RouterProvider router={router} />
        </TooltipProvider>
      </BridgeProvider>
    </LocaleProvider>,
  );
  return router;
}

const PAGES: [string, string][] = [
  ['/', 'I tuoi server'],
  ['/add', 'Aggiungi un server'],
  ['/add/x', 'Aggiungi un server'],
  ['/connect', 'Collega un server'],
  ['/connect/x', 'Collega un server'],
];

const AREAS: [string, string][] = [
  ['/server/x/overview', 'Panoramica'],
  ['/server/x/updates', 'Aggiornamenti'],
  ['/server/x/people', 'Persone e inviti'],
  ['/server/x/keys', 'Chiavi delle fonti'],
  ['/server/x/domain', 'Dominio e HTTPS'],
  ['/server/x/access', 'Accesso'],
  ['/server/x/logs', 'Log'],
  ['/server/x/settings', 'Impostazioni del server'],
];

describe('routes', () => {
  it.each(PAGES)('%s shows its page', async (path, title) => {
    at(path);
    expect(await screen.findByRole('heading', { name: title })).toBeInTheDocument();
  });

  it.each(AREAS)('%s shows its area inside the server layout', async (path, title) => {
    at(path);
    expect((await screen.findAllByText('Libreria Rossi')).length).toBeGreaterThan(0);
    expect(screen.getByRole('navigation', { name: 'Sezioni del server' })).toBeInTheDocument();
    expect(await screen.findByRole('heading', { level: 1, name: title })).toBeInTheDocument();
  });

  it('sends /server/x to its overview', async () => {
    const router = at('/server/x');
    expect(await screen.findByRole('heading', { level: 1, name: 'Panoramica' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/server/x/overview');
  });

  it('sends an unknown area to the overview, and an unknown page to the list', async () => {
    const router = at('/server/x/nope');
    expect(await screen.findByRole('heading', { level: 1, name: 'Panoramica' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/server/x/overview');
    expect(at('/boh').state.location.pathname).toBe('/');
  });

  it('sends a server that does not exist back to the list', async () => {
    const router = at('/server/nessuno/overview');
    expect(await screen.findByRole('heading', { name: 'I tuoi server' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/');
  });
});

describe('App', () => {
  it('opens on the route of the hash', () => {
    window.location.hash = '#/connect';
    render(
      <LocaleProvider locale="it">
        <BridgeProvider bridge={createMockBridge(emptyMockData(), { forcedTheme: 'dark' })}>
          <App />
        </BridgeProvider>
      </LocaleProvider>,
    );
    expect(screen.getByRole('heading', { name: 'Collega un server' })).toBeInTheDocument();
    expect(document.documentElement).toHaveClass('dark');
    document.documentElement.classList.remove('dark');
    window.location.hash = '';
  });
});
