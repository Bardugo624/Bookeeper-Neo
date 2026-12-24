import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { LabelBatch } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { module } from './routes';
import { fakeSheets } from './testingSheets';
import { fakeBatch, fakeBatches } from './testingBatches';

// Radix Menu needs these in jsdom.
const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

const NOW = Math.floor(Date.now() / 1000);
const DAY = 86_400;

function show(start: LabelBatch[], opts: { failList?: boolean } = {}) {
  const fake = fakeBatches(start);
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const p = new URL(r.path, 'http://x').pathname;
      if (p === '/api/v1/me') return ok(ME);
      if (opts.failList && p === '/api/v1/labels/batches') return { status: 500, body: { error_code: 'internal', message: 'x' } };
      const answer = fakeSheets().handle(r) ?? fake.handle(r);
      if (answer) return answer;
      if (p === '/api/v1/labels/queue') return ok({ books: [], rows: [], last_printed_at: NOW });
      if (p === '/api/v1/labels/count') return ok({ books: 0, rows: 0, total: 0 });
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  const base = platform.transport.bind(platform);
  platform.transport = (id) => ({
    ...base(id),
    async requestRaw(req) {
      return fake.raw(req) ?? { status: 404, bytes: new Uint8Array(), contentType: 'text/plain', headers: {} };
    },
  });
  const view = renderApp({ platform, modules: [module], route: '/labels?tab=history' });
  return { ...view, fake, platform };
}

const answered = (over: Partial<LabelBatch>): LabelBatch =>
  fakeBatch({ status: 'answered', answered_by: 'Anna', can_undo: false, ...over });

describe('HistoryList', () => {
  it('rows_say_when_who_and_which_cells', async () => {
    show([
      answered({ id: 'a', created_at: NOW - 40 * DAY, created_by: 'Marco', count: 63, first_cell: 1, redo: 2 }),
      answered({ id: 'b', created_at: NOW - 50 * DAY, created_by: 'Paola', count: 6, books: 0, rows: 6, first_cell: 1, format: 'striscia' }),
      answered({ id: 'c', created_at: NOW - 60 * DAY, created_by: 'Paola', count: 148, first_cell: 1, shelf_name: 'Libreria grande' }),
    ]);
    const rows = await screen.findAllByTestId('history-row');
    expect(rows).toHaveLength(3);
    expect(within(rows[0]!).getByText('Marco')).toBeInTheDocument();
    expect(within(rows[0]!).getByText('63 etichette · 2 da rifare')).toBeInTheDocument();
    expect(within(rows[0]!).getByText('1–63 · Dorso')).toBeInTheDocument();
    expect(within(rows[1]!).getByText('6 etichette di ripiano')).toBeInTheDocument();
    expect(within(rows[1]!).getByText(/^1–6 · Striscia$/)).toBeInTheDocument();
    expect(within(rows[2]!).getByText('148 etichette, Libreria grande')).toBeInTheDocument();
    expect(within(rows[2]!).getByText('3 fogli · Dorso')).toBeInTheDocument();
    expect(screen.getByText('Le ultime 50 stampe. Ristampare usa il posto che ogni libro ha oggi.')).toBeInTheDocument();
  });

  it('the_waiting_one_leads_to_the_question', async () => {
    const user = userEvent.setup();
    const { router } = show([
      answered({ id: 'old', created_at: NOW - 30 * DAY }),
      fakeBatch({ id: 'wait', created_at: NOW - DAY, count: 20, first_cell: 50 }),
    ]);
    const rows = await screen.findAllByTestId('history-row');
    // The waiting batch is on top, whatever the order the server gave.
    expect(rows[0]).toHaveAttribute('data-pending', 'true');
    expect(within(rows[0]!).getByText(/^Ieri alle /)).toBeInTheDocument();
    expect(within(rows[0]!).getByText('20 etichette')).toBeInTheDocument();
    expect(within(rows[0]!).getByText('50–65, poi 1–4 · Dorso')).toBeInTheDocument();
    expect(within(rows[0]!).queryByRole('button', { name: 'Ristampa questo lotto' })).not.toBeInTheDocument();
    await user.click(within(rows[0]!).getByRole('button', { name: 'Rispondi' }));
    expect(router.state.location.search).toBe('');
    await waitFor(() => expect(screen.getByTestId('pending-question')).toHaveFocus());
  });

  it('only_the_last_can_be_undone', async () => {
    const user = userEvent.setup();
    const { fake } = show([answered({ id: 'last', can_undo: true }), answered({ id: 'before', created_at: NOW - 3 * DAY })]);
    const rows = await screen.findAllByTestId('history-row');
    await user.click(within(rows[1]!).getByRole('button', { name: /Altre azioni/ }));
    expect(await screen.findByRole('menuitem', { name: 'Apri il PDF di allora' })).toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: 'Annulla la conferma' })).not.toBeInTheDocument();
    await user.keyboard('{Escape}');
    await user.click(within(rows[0]!).getByRole('button', { name: /Altre azioni/ }));
    await user.click(await screen.findByRole('menuitem', { name: 'Annulla la conferma' }));
    await waitFor(() => expect(fake.undos).toEqual(['last']));
  });

  it('the_old_pdf_opens', async () => {
    const user = userEvent.setup();
    const { fake, platform } = show([answered({ id: 'x' })]);
    await user.click(await screen.findByRole('button', { name: /Altre azioni/ }));
    await user.click(await screen.findByRole('menuitem', { name: 'Apri il PDF di allora' }));
    await waitFor(() => expect(platform.openedFiles).toHaveLength(1));
    expect(fake.pdfs.map((p) => p.id)).toEqual(['x']);
    expect(platform.openedFiles[0]).toMatchObject({ mime: 'application/pdf' });
  });

  it('reprint_hands_over_the_batch', async () => {
    const user = userEvent.setup();
    const { router } = show([answered({ id: 'x' })]);
    await user.click(await screen.findByRole('button', { name: 'Ristampa questo lotto' }));
    expect(router.state.location.search).toBe('?batch=x');
  });

  it('empty_and_error', async () => {
    show([]);
    expect(await screen.findByText('Nessuna stampa finora')).toBeInTheDocument();
    expect(screen.getByText('Qui trovi ogni PDF che crei, per ristamparlo se un foglio si rovina.')).toBeInTheDocument();
  });

  it('error_offers_a_retry', async () => {
    show([], { failList: true });
    expect(await screen.findByRole('button', { name: /Riprova/ })).toBeInTheDocument();
  });
});
