import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import { renderRoutes } from '../shell/testing';
import { FirstRun } from './FirstRun';

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname + l.search}</output>;
}

const routes = [{ path: '*', element: (<><FirstRun /><Where /></>) }];

describe('FirstRun', () => {
  it('says what Admin does and offers the two ways', () => {
    renderRoutes(routes, '/');
    expect(screen.getByRole('heading', { level: 1, name: 'Il tuo primo server' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Su questo computer' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Su una VPS' })).toBeInTheDocument();
  });

  it('goes to the wizard on this computer', async () => {
    renderRoutes(routes, '/');
    await userEvent.click(screen.getByRole('button', { name: 'Installa qui' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/add?place=local');
  });

  it('goes to the wizard on a VPS', async () => {
    renderRoutes(routes, '/');
    await userEvent.click(screen.getByRole('button', { name: 'Installa su una VPS' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/add?place=vps');
  });

  it('links to the server that already exists', async () => {
    renderRoutes(routes, '/');
    expect(screen.getByText(/Hai già un server Bookeeper\?/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole('link', { name: 'Collegalo' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/connect');
  });
});
