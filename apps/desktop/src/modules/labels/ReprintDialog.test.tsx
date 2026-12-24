import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { LabelBook, LabelEntry, ShelfOut } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import type { AppModule } from '../../app';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { MAX_LABELS, ReprintDialog, type ReprintChoice } from './ReprintDialog';

const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

const shelf = (i: number, rows = 6): ShelfOut =>
  ({ id: `s${i}`, name: i === 4 ? 'Libreria grande' : `Mobile ${i}`, rows, slots_per_row: 10, color: 'sage', icon: null, label_code: i, room_id: null, capacity: rows * 10, book_count: 0, created_at: 0, updated_at: 0 }) as ShelfOut;

const book = (id: string, row: number): LabelBook => ({
  book_id: id, title: id, authors: [], progressive_number: null, printed: null, reason: 'new',
  location: { shelf_id: 's4', shelf_name: 'Libreria grande', room_name: null, label_code: 4, row, slot: 1 },
});

/** `perRow` books on each requested row, a label for each row, and the cabinet's own. */
function entriesFor(rows: number[] | null, perRow: number): LabelEntry[] {
  const wanted = rows ?? [1, 2, 3, 4, 5, 6];
  const out: LabelEntry[] = [{ kind: 'shelf', shelf: { shelf_id: 's4', shelf_name: 'Libreria grande', room_name: null, label_code: 4, rows: 6 } }];
  for (const row of wanted) {
    out.push({ kind: 'row', row: { shelf_id: 's4', shelf_name: 'Libreria grande', room_name: null, label_code: 4, row } });
    for (let i = 0; i < perRow; i++) out.push({ kind: 'book', book: book(`b${row}-${i}`, row) });
  }
  return out;
}

function setup(perRow = 3, release?: Promise<void>) {
  const onContinue = vi.fn<(c: ReprintChoice) => void>();
  const onClose = vi.fn();
  const mod: AppModule = {
    id: 'labels',
    routes: [{ path: '/labels', element: <ReprintDialog shelves={[shelf(4), shelf(5)]} initial="s4" onClose={onClose} onContinue={onContinue} /> }],
  };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: async (r) => {
      if (r.path === '/api/v1/me') return ok(ME);
      if (r.path === '/api/v1/labels/entries') {
        if (release) await release;
        const sel = (r.body as { shelf: { rows: number[] | null } }).shelf;
        return ok({ entries: entriesFor(sel.rows, perRow), missing: 0, shelf_name: 'Libreria grande' });
      }
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  renderApp({ platform, modules: [mod], route: '/labels' });
  return { onContinue, onClose, platform };
}

describe('ReprintDialog', () => {
  it('everything_but_the_cabinet_is_ticked', async () => {
    setup();
    expect(await screen.findByText('18')).toBeInTheDocument();
    expect(screen.getByRole('checkbox', { name: 'I libri' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'I ripiani' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: /^Il mobile/ })).not.toBeChecked();
    expect(screen.getByRole('button', { name: 'Tutti' })).toHaveAttribute('aria-pressed', 'true');
    // 18 books and 6 shelf labels, on a dorso sheet of 65.
    expect(screen.getByTestId('reprint-total')).toHaveTextContent('24 etichette, 1 foglio');
  });

  it('counts_follow_the_chosen_shelves', async () => {
    const user = userEvent.setup();
    const { platform } = setup();
    await screen.findByText('18');
    await user.click(screen.getByRole('button', { name: 'Ripiano 1' }));
    await user.click(screen.getByRole('button', { name: 'Ripiano 2' }));
    await waitFor(() => expect(screen.getByTestId('reprint-total')).toHaveTextContent('8 etichette, 1 foglio'));
    expect(screen.getByRole('button', { name: 'Tutti' })).toHaveAttribute('aria-pressed', 'false');
    const last = platform.calls.filter((c) => c.path === '/api/v1/labels/entries').at(-1)?.body;
    expect(last).toMatchObject({ shelf: { shelf_id: 's4', rows: [1, 2] } });
    await user.click(screen.getByRole('checkbox', { name: /^Il mobile/ }));
    expect(screen.getByTestId('reprint-total')).toHaveTextContent('9 etichette, 1 foglio');
  });

  it('shows_no_old_numbers_while_new_ones_arrive', async () => {
    const user = userEvent.setup();
    let open!: () => void;
    const gate = new Promise<void>((r) => (open = r));
    setup(3, gate);
    expect(await screen.findByTestId('reprint-total')).toHaveTextContent('Conto le etichette');
    expect(screen.getByRole('button', { name: 'Continua' })).toBeDisabled();
    open();
    await screen.findByText('18');
    await user.click(screen.getByRole('button', { name: 'Ripiano 3' }));
    // The next read answers at once; the totals are only ever those of the rows in view.
    await waitFor(() => expect(screen.getByTestId('reprint-total')).toHaveTextContent('4 etichette'));
  });

  it('continue_opens_those_labels', async () => {
    const user = userEvent.setup();
    const { onContinue } = setup();
    await screen.findByText('18');
    await user.click(screen.getByRole('button', { name: 'Ripiano 2' }));
    await user.click(screen.getByRole('checkbox', { name: /^Il mobile/ }));
    await waitFor(() => expect(screen.getByTestId('reprint-total')).toHaveTextContent('5 etichette'));
    await user.click(screen.getByRole('button', { name: 'Continua' }));
    expect(onContinue).toHaveBeenCalledWith({ shelfId: 's4', rows: [2], books: true, rowLabels: true, shelfLabel: true });
  });

  it('nothing_to_print', async () => {
    const user = userEvent.setup();
    setup(0);
    await screen.findByText('6');
    await user.click(screen.getByRole('checkbox', { name: 'I ripiani' }));
    expect(await screen.findByText(/niente da stampare/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Continua' })).toBeDisabled();
    expect(screen.getByTestId('reprint-total')).toHaveTextContent('0 etichette');
  });

  it('too_many', async () => {
    setup(MAX_LABELS);
    expect(await screen.findByText(/più di 2\.?000 etichette/)).toBeInTheDocument();
    expect(screen.getByText(/scegli meno ripiani/)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Continua' })).toBeDisabled();
  });
});
