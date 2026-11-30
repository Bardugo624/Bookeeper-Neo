import { render, screen } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import { describe, expect, it } from 'vitest';
import { BridgeProvider } from '../bridge';
import { createMockBridge, emptyMockData } from '../bridge/mock';
import { LocaleProvider } from '../shell/i18n';
import { TooltipProvider } from '@bookeeper/ui/overlays';
import { App, routes } from './App';

function at(path: string) {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <LocaleProvider locale="it">
      <BridgeProvider bridge={createMockBridge(emptyMockData())}>
        <TooltipProvider>
          <RouterProvider router={router} />
        </TooltipProvider>
      </BridgeProvider>
    </LocaleProvider>,
  );
  return router;
}

const STUBS: [string, string][] = [
  ['/', 'I tuoi server'],
  ['/add', 'Aggiungi un server'],
  ['/add/x', 'Aggiungi un server'],
  ['/connect', 'Collega un server'],
  ['/connect/x', 'Collega un server'],
  ['/server/x/overview', 'Panoramica'],
  ['/server/x/updates', 'Aggiornamenti'],
  ['/server/x/people', 'Persone'],
  ['/server/x/keys', 'Chiavi delle fonti'],
  ['/server/x/domain', 'Dominio e HTTPS'],
  ['/server/x/access', 'Accesso'],
  ['/server/x/logs', 'Log'],
  ['/server/x/settings', 'Impostazioni del server'],
];

describe('routes', () => {
  it.each(STUBS)('%s shows its stub', (path, title) => {
    at(path);
    expect(screen.getByRole('heading', { name: title })).toBeInTheDocument();
  });

  it('wraps a server area in the server layout', () => {
    at('/server/x/logs');
    expect(screen.getByRole('heading', { name: 'Server' })).toBeInTheDocument();
  });

  it('sends /server/x to its overview', () => {
    const router = at('/server/x');
    expect(router.state.location.pathname).toBe('/server/x/overview');
    expect(screen.getByRole('heading', { name: 'Panoramica' })).toBeInTheDocument();
  });

  it('sends an unknown area to the overview, and an unknown page to the list', () => {
    expect(at('/server/x/nope').state.location.pathname).toBe('/server/x/overview');
    expect(at('/boh').state.location.pathname).toBe('/');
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
