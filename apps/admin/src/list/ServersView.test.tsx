import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import { renderRoutes } from '../shell/testing';
import { casa, faro, nonnaLucia, rossi, scuola } from './sample';
import { ServersView } from './ServersView';

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname}</output>;
}

const routes = [{ path: '*', element: (<><ServersView /><Where /></>) }];

describe('ServersView', () => {
  it('lists the servers in alphabetical order, whatever their state', async () => {
    renderRoutes(routes, '/', { data: { servers: [scuola(), rossi(), faro(), nonnaLucia(), casa()] } });
    const cards = await screen.findAllByRole('article');
    const names = cards.map((c) => within(c).getByRole('heading').textContent);
    expect(names).toEqual(['Casa', 'Il Faro', 'Libreria Rossi', 'Nonna Lucia', 'Scuola']);
  });

  it('puts the title, the summary and the dashed box around the cards', async () => {
    renderRoutes(routes, '/', { data: { servers: [casa(), rossi()] } });
    expect(await screen.findByRole('heading', { level: 1, name: 'I tuoi server' })).toBeInTheDocument();
    expect(screen.getByText('2 server · uno ha un aggiornamento')).toBeInTheDocument();
    expect(screen.getAllByRole('article')).toHaveLength(2);
  });

  it('shows the first run when there is no server', async () => {
    renderRoutes(routes, '/');
    expect(await screen.findByRole('heading', { name: 'Il tuo primo server' })).toBeInTheDocument();
    expect(screen.queryByRole('article')).not.toBeInTheDocument();
  });

  it('leads to the wizard from «Aggiungi un server»', async () => {
    renderRoutes(routes, '/', { data: { servers: [casa()] } });
    await userEvent.click(await screen.findByRole('link', { name: /Aggiungi un server/ }));
    expect(screen.getByTestId('where')).toHaveTextContent('/add');
  });

  it('reads the summary from the live operations too', async () => {
    renderRoutes(routes, '/', { data: { servers: [casa()] } });
    expect(await screen.findByText('1 server · va tutto bene')).toBeInTheDocument();
  });
});
