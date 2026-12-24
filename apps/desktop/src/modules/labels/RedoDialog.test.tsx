import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LabelBatch } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import type { AppModule } from '../../app/types';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { RedoDialog } from './RedoDialog';
import { fakeBatch, fakeBatches, type FakeBatches } from './testingBatches';

const render = vi.hoisted(() => vi.fn());
vi.mock('./pdfPreview', () => ({ renderPdfPage: render, DrawSuperseded: class extends Error {} }));

const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

let server: FakeBatches;
let closed: number;
let answered: number;

function show(batch: LabelBatch) {
  server = fakeBatches([batch]);
  closed = 0;
  answered = 0;
  const mod: AppModule = {
    id: 't',
    routes: [{ path: '/t', element: <RedoDialog batch={batch} onClose={() => (closed += 1)} onAnswered={() => (answered += 1)} /> }],
  };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) =>
      new URL(r.path, 'http://x').pathname === '/api/v1/me' ? ok(ME) : (server.handle(r) ?? { status: 404, body: { error_code: 'not_found', message: 'x' } }),
  });
  const base = platform.transport.bind(platform);
  platform.transport = (id) => ({
    ...base(id),
    async requestRaw(req) {
      return server.raw(req) ?? { status: 404, bytes: new Uint8Array(), contentType: 'text/plain', headers: {} };
    },
  });
  return renderApp({ platform, modules: [mod], route: '/t' });
}

beforeEach(() => {
  render.mockReset();
  render.mockResolvedValue(2);
});
afterEach(() => window.localStorage.clear());

// 20 labels from cell 60 of 65: 6 on the first sheet (positions 0–5, cells 60–65), 14 on the second (cells 1–14).
const twoSheets = () => fakeBatch({ count: 20, first_cell: 60 });

describe('RedoDialog', () => {
  it('draws_the_pdf_of_the_batch_with_the_cells_over_it', async () => {
    show(twoSheets());
    expect(await screen.findByRole('group', { name: 'Etichette del foglio' })).toBeInTheDocument();
    await waitFor(() => expect(render).toHaveBeenCalled());
    expect(server.pdfs).toEqual([{ id: 'b1', x: '0', y: '0' }]);
    expect(screen.getByRole('img', { name: 'Anteprima del foglio 1 di 2' })).toBeInTheDocument();
    expect(screen.getAllByText('Foglio 1 di 2')).toHaveLength(1);
  });

  it('picked_cells_are_sent_as_positions', async () => {
    const user = userEvent.setup();
    show(twoSheets());
    await user.click(await screen.findByRole('button', { name: 'Casella 62: Libro 2' }));
    expect(screen.getByRole('button', { name: 'Casella 62: Libro 2' })).toHaveAttribute('aria-pressed', 'true');
    // The second sheet starts again at cell 1: cell 3 there is position 6 + 2 = 8.
    await user.click(screen.getByRole('button', { name: 'Foglio successivo' }));
    expect(screen.getByRole('img', { name: 'Anteprima del foglio 2 di 2' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Casella 3: Libro 8' }));
    const list = screen.getByRole('list');
    expect(within(list).getByText('Libro 2')).toBeInTheDocument();
    expect(within(list).getByText('foglio 1, casella 62')).toBeInTheDocument();
    expect(within(list).getByText('foglio 2, casella 3')).toBeInTheDocument();
    expect(screen.getByText('Da rifare · 2')).toBeInTheDocument();
    expect(screen.getByText(/dalla 15 del foglio nuovo/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Conferma le altre 18' }));
    await waitFor(() => expect(server.answers).toEqual([{ id: 'b1', body: { redo: [2, 8], not_out: [] } }]));
    await waitFor(() => expect(answered).toBe(1));
    expect(closed).toBe(1);
  });

  it('an_entry_comes_off_the_list_with_its_cross', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    await user.click(await screen.findByRole('button', { name: 'Casella 6: Libro 1' }));
    await user.click(await screen.findByRole('button', { name: 'Casella 7: Libro 2' }));
    await user.click(screen.getByRole('button', { name: 'Togli «Libro 1» dall\'elenco' }));
    expect(screen.getByRole('button', { name: 'Casella 6: Libro 1' })).toHaveAttribute('aria-pressed', 'false');
    // First cell above 1 on one sheet: positions, not cells.
    await user.click(screen.getByRole('button', { name: 'Conferma le altre 2' }));
    await waitFor(() => expect(server.answers[0]?.body).toEqual({ redo: [2], not_out: [] }));
  });

  it('a_sheet_that_did_not_come_out', async () => {
    const user = userEvent.setup();
    show(twoSheets());
    await screen.findByRole('group', { name: 'Etichette del foglio' });
    await user.click(screen.getByRole('button', { name: 'Foglio successivo' }));
    // A mark made before is ignored once the sheet did not come out.
    await user.click(screen.getByRole('button', { name: 'Casella 3: Libro 8' }));
    await user.click(screen.getByRole('button', { name: 'Questo foglio non è uscito' }));
    expect(screen.getByText(/Il foglio 2 non è uscito: le sue etichette restano com'erano e le sue caselle non contano/)).toBeInTheDocument();
    expect(screen.getByText('Da rifare · 0')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Casella 3: Libro 8' })).toHaveAttribute('aria-disabled', 'true');
    // The sheet in hand becomes the last one that came out: the first, full to its last cell.
    expect(screen.getByText(/la prossima stampa parte da un foglio nuovo/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Conferma le altre 6' }));
    await waitFor(() => expect(server.answers).toEqual([{ id: 'b1', body: { redo: [], not_out: [1] } }]));
  });

  it('when_no_sheet_came_out_the_sheet_in_hand_stays', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    await user.click(await screen.findByRole('button', { name: 'Questo foglio non è uscito' }));
    expect(screen.getByText('Nessun foglio è uscito: il foglio che hai in mano non cambia.')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Nessuna è buona' }));
    await waitFor(() => expect(server.answers[0]?.body).toEqual({ redo: [], not_out: [0] }));
    // Undone on the same sheet.
    expect(screen.queryByText('Il foglio 1 non è uscito')).toBeNull();
  });

  it('none_is_good', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    expect(await screen.findByRole('button', { name: 'Conferma tutte' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Tutto questo foglio' }));
    expect(screen.getByText('Da rifare · 3')).toBeInTheDocument();
    // Nothing to confirm: the same rule, without the count.
    const none = screen.getByRole('button', { name: 'Nessuna è buona' });
    expect(screen.getByText(/dalla 8 del foglio iniziato/)).toBeInTheDocument();
    await user.click(none);
    await waitFor(() => expect(server.answers).toEqual([{ id: 'b1', body: { redo: [0, 1, 2], not_out: [] } }]));
  });

  it('the_whole_sheet_can_be_given_back', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    await user.click(await screen.findByRole('button', { name: 'Tutto questo foglio' }));
    await user.click(screen.getByRole('button', { name: 'Nessuna di questo foglio' }));
    expect(screen.getByText('Da rifare · 0')).toBeInTheDocument();
  });

  it('keyboard_only', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    const grid = await screen.findByRole('group', { name: 'Etichette del foglio' });
    // The sheet is one stop of Tab: from there the arrows move, Enter chooses.
    for (let i = 0; i < 12 && !grid.contains(document.activeElement); i++) await user.tab();
    expect(grid.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).toHaveAttribute('data-cell', '5');
    await user.keyboard('{ArrowRight}');
    expect(document.activeElement).toHaveAttribute('data-cell', '6');
    // The arrows alone choose nothing.
    expect(screen.getByText('Da rifare · 0')).toBeInTheDocument();
    await user.keyboard('{Enter}');
    expect(screen.getByText('Da rifare · 1')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Casella 6: Libro 1' })).toHaveAttribute('aria-pressed', 'true');
    await user.keyboard(' ');
    expect(screen.getByText('Da rifare · 0')).toBeInTheDocument();
    await user.keyboard('{Enter}');
    const confirm = screen.getByRole('button', { name: 'Conferma le altre 2' });
    for (let i = 0; i < 12 && document.activeElement !== confirm; i++) await user.tab();
    expect(confirm).toHaveFocus();
    await user.keyboard('{Enter}');
    await waitFor(() => expect(server.answers[0]?.body).toEqual({ redo: [1], not_out: [] }));
  });

  it('a_long_list_does_not_slow_the_dialog', async () => {
    const user = userEvent.setup();
    // 150 labels from cell 1: three sheets.
    show(fakeBatch({ count: 150, first_cell: 1 }));
    await screen.findByRole('group', { name: 'Etichette del foglio' });
    for (let p = 0; p < 3; p++) {
      await user.click(screen.getByRole('button', { name: 'Tutto questo foglio' }));
      if (p < 2) await user.click(screen.getByRole('button', { name: 'Foglio successivo' }));
    }
    expect(screen.getByText('Da rifare · 150')).toBeInTheDocument();
    expect(within(screen.getByRole('list')).getAllByRole('listitem')).toHaveLength(100);
    await user.click(screen.getByRole('button', { name: 'Mostra altri 50' }));
    expect(within(screen.getByRole('list')).getAllByRole('listitem')).toHaveLength(150);
  });

  it('back_closes_without_answering', async () => {
    const user = userEvent.setup();
    show(fakeBatch({ count: 3, first_cell: 5 }));
    await user.click(await screen.findByRole('button', { name: 'Indietro' }));
    expect(closed).toBe(1);
    expect(server.answers).toEqual([]);
  });
});
