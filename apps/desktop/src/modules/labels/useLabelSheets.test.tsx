import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it } from 'vitest';
import { renderApp } from '../../app/testing';
import type { AppModule } from '../../app/types';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { DEFAULT_DEVICE, readDevice, writeDevice } from './labelsDevice';
import { fakeSheets, type FakeSheets } from './testingSheets';
import { useLabelSheets } from './useLabelSheets';

function Probe() {
  const { sheet, setNextCell, saving, error } = useLabelSheets();
  return (
    <div>
      <output data-testid="cell">{sheet.next_cell}</output>
      <output data-testid="by">{sheet.updated_by ?? '-'}</output>
      <output data-testid="saving">{String(saving)}</output>
      <output data-testid="error">{error ? 'error' : 'none'}</output>
      <button type="button" onClick={() => setNextCell(40)}>
        forty
      </button>
    </div>
  );
}

function show(server: FakeSheets) {
  const mod: AppModule = { id: 't', routes: [{ path: '/t', element: <Probe /> }] };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => (new URL(r.path, 'http://x').pathname === '/api/v1/me' ? ok(ME) : (server.handle(r) ?? { status: 404, body: { error_code: 'not_found', message: 'x' } })),
  });
  return renderApp({ platform, modules: [mod], route: '/t' });
}

afterEach(() => writeDevice(DEFAULT_DEVICE));

describe('useLabelSheets', () => {
  it('the_first_visit_hands_over_the_started_sheet', async () => {
    writeDevice({ ...DEFAULT_DEVICE, nextCell: { dorso: 25, striscia: 1, grande: 1 } });
    const server = fakeSheets();
    show(server);
    await waitFor(() => expect(screen.getByTestId('cell')).toHaveTextContent('25'));
    expect(server.puts).toEqual([{ format: 'dorso', next_cell: 25, only_if_unset: true }]);
    // The computer forgets it: the server has it now.
    await waitFor(() => expect(readDevice().nextCell.dorso).toBe(1));
  });

  it('a_sheet_already_shared_wins', async () => {
    writeDevice({ ...DEFAULT_DEVICE, nextCell: { dorso: 25, striscia: 1, grande: 1 } });
    const server = fakeSheets({ dorso: 40 }, 'Paola');
    show(server);
    await waitFor(() => expect(screen.getByTestId('cell')).toHaveTextContent('40'));
    expect(screen.getByTestId('by')).toHaveTextContent('Paola');
    expect(server.puts).toHaveLength(0);
    await waitFor(() => expect(readDevice().nextCell.dorso).toBe(1));
  });

  it('a_failed_save_goes_back', async () => {
    const user = userEvent.setup();
    const server = fakeSheets({ dorso: 25 });
    show(server);
    await waitFor(() => expect(screen.getByTestId('cell')).toHaveTextContent('25'));
    server.failPut = 500;
    await user.click(screen.getByRole('button', { name: 'forty' }));
    // At once the new value shows; then it goes back and the error shows.
    await waitFor(() => expect(screen.getByTestId('error')).toHaveTextContent('error'));
    expect(screen.getByTestId('cell')).toHaveTextContent('25');
    expect(server.sheets.find((s) => s.format === 'dorso')?.next_cell).toBe(25);
    server.failPut = undefined;
    await user.click(screen.getByRole('button', { name: 'forty' }));
    await waitFor(() => expect(screen.getByTestId('cell')).toHaveTextContent('40'));
    expect(screen.getByTestId('error')).toHaveTextContent('none');
  });
});
