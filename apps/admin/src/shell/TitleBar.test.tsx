import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { createMemoryRouter, Outlet, RouterProvider } from 'react-router';
import { createMockBridge, emptyMockData } from '../bridge/mock';
import { TitleBar } from './TitleBar';
import { renderRoutes, renderWithBridge } from './testing';

const routes = (onOpen = vi.fn()) => [{ element: <><TitleBar onOpenSettings={onOpen} /><Outlet /></>, children: [{ path: '*', element: null }] }];

describe('TitleBar', () => {
  it('shows the mark and the name outside the server pages', () => {
    renderRoutes(routes(), '/');
    expect(screen.getByText('Bookeeper Admin')).toBeInTheDocument();
  });

  it('shows the whole bar outside the servers: the mark, «Impostazioni» and the window controls', () => {
    renderRoutes(routes(), '/');
    expect(screen.getByRole('button', { name: 'Impostazioni' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Chiudi' })).toBeInTheDocument();
    expect(document.querySelector('img')).toBeInTheDocument();
  });

  it('draws nothing inside a server, where the sidebar has its own bar', () => {
    renderRoutes(routes(), '/server/x/overview');
    expect(screen.queryByText('Bookeeper Admin')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Impostazioni' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Chiudi' })).not.toBeInTheDocument();
  });

  it('opens the Settings from the button, with the button as origin', async () => {
    const onOpen = vi.fn();
    renderRoutes(routes(onOpen), '/');
    const button = screen.getByRole('button', { name: 'Impostazioni' });
    await userEvent.click(button);
    expect(onOpen).toHaveBeenCalledWith(button);
  });

  it('drives the window', async () => {
    const { bridge } = renderRoutes(routes(), '/');
    await userEvent.click(screen.getByRole('button', { name: 'Riduci' }));
    await userEvent.click(screen.getByRole('button', { name: 'Ingrandisci' }));
    await userEvent.click(screen.getByRole('button', { name: 'Chiudi' }));
    expect(bridge.calls.map((c) => c.method)).toEqual(expect.arrayContaining(['minimize', 'toggleMaximize', 'close']));
  });

  it('offers «Ripristina» when the window is maximized', async () => {
    const bridge = createMockBridge(emptyMockData());
    bridge.isMaximized = async () => true;
    const router = createMemoryRouter(routes(), { initialEntries: ['/'] });
    renderWithBridge(<RouterProvider router={router} />, { bridge });
    expect(await screen.findByRole('button', { name: 'Ripristina' })).toBeInTheDocument();
  });
});
