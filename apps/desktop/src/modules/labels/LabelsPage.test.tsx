import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { useQueryClient } from '@tanstack/react-query';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { LabelBatch, LabelBook, LabelEntry, LabelQueue, LabelRow, ShelfOut } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { DEFAULT_DEVICE, writeDevice } from './labelsDevice';
import { module } from './routes';
import { fakeBatch, fakeBatches } from './testingBatches';
import { fakeSheets, type FakeSheets } from './testingSheets';

const hoisted = vi.hoisted(() => ({ onSave: null as null | (() => void) }));

// The preview needs a PDF; this stand-in «saves»: a batch is made and waits for its answer.
vi.mock('./PreviewDialog', () => ({
  PreviewDialog: ({ onPending, onClose }: { onPending(r: { error?: unknown }): void; onClose(): void }) => {
    const queryClient = useQueryClient();
    return (
      <button
        type="button"
        onClick={async () => {
          hoisted.onSave?.();
          await queryClient.invalidateQueries();
          onPending({});
          onClose();
        }}
      >
        Salva finto
      </button>
    );
  },
}));

// Radix Select needs these in jsdom.
const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

const NOW = Math.floor(Date.now() / 1000);

function lbook(id: string, over: Partial<LabelBook> = {}, spot?: { unit: number; row: number; slot: number }): LabelBook {
  return {
    book_id: id,
    title: `Libro ${id}`,
    authors: [`Autore ${id}`],
    progressive_number: null,
    location: spot
      ? { shelf_id: `s${spot.unit}`, shelf_name: `Mobile ${spot.unit}`, room_name: 'Soggiorno', label_code: spot.unit, row: spot.row, slot: spot.slot }
      : null,
    printed: null,
    reason: 'new',
    ...over,
  };
}

function lrow(unit: number, row: number): LabelRow {
  return { shelf_id: `s${unit}`, shelf_name: `Mobile ${unit}`, room_name: 'Soggiorno', label_code: unit, row };
}

const emptyQueue: LabelQueue = { books: [], rows: [], last_printed_at: NOW };

interface World {
  queue?: LabelQueue;
  role?: 'owner' | 'member' | 'guest';
  oldServer?: boolean;
  failQueue?: boolean;
  shelves?: ShelfOut[];
  /** The started sheet of the dorso format (default: none). */
  sheet?: number;
  /** The server does not know `/labels/sheets`. */
  oldSheets?: boolean;
  /** What the queue holds after the prints are confirmed (default: empty). */
  afterPrint?: LabelQueue;
  /** What `POST /labels/entries` answers for a batch. */
  batchEntries?: { entries: LabelEntry[]; missing: number };
  /** What `POST /labels/entries` answers for a cabinet. */
  shelfEntries?: { entries: LabelEntry[]; missing: number; shelf_name: string };
  /** The batches the server holds, newest first. */
  batches?: LabelBatch[];
}

const shelf = (i: number, rows = 3): ShelfOut =>
  ({ id: `s${i}`, name: `Mobile ${i}`, rows, slots_per_row: 10, color: 'sage', icon: null, label_code: i, room_id: null, capacity: rows * 10, book_count: 0, created_at: 0, updated_at: 0 }) as ShelfOut;

function show(w: World, route = '/labels') {
  const sheets: FakeSheets = fakeSheets(w.sheet === undefined ? {} : { dorso: w.sheet });
  const batches = fakeBatches(w.batches ?? []);
  hoisted.onSave = () => {
    batches.batches = [fakeBatch({ count: 3 })];
  };
  batches.onAnswer = () => {
    w.queue = w.afterPrint ?? emptyQueue;
  };
  sheets.old = w.oldSheets;
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const url = new URL(r.path, 'http://x');
      const p = url.pathname;
      if (p === '/api/v1/me') return ok({ ...ME, user: { ...ME.user, role: w.role ?? 'owner' } });
      const sheetsAnswer = sheets.handle(r) ?? batches.handle(r);
      if (sheetsAnswer) return sheetsAnswer;
      if (p === '/api/v1/labels/queue') {
        if (w.oldServer) return { status: 404, body: { error_code: 'not_found', message: 'x' } };
        if (w.failQueue) return { status: 500, body: { error_code: 'internal', message: 'x' } };
        return ok(w.queue ?? emptyQueue);
      }
      if (p === '/api/v1/labels/printed') {
        w.queue = w.afterPrint ?? emptyQueue;
        return { status: 204, body: null };
      }
      if (p === '/api/v1/labels/count') {
        const q = w.queue ?? emptyQueue;
        return ok({ books: q.books.length, rows: q.rows.length, total: q.books.length + q.rows.length });
      }
      if (p === '/api/v1/labels/entries') {
        const body = r.body as { books?: string[]; batch?: string; shelf?: unknown };
        if (body.shelf) return ok(w.shelfEntries ?? { entries: [], missing: 0, shelf_name: 'x' });
        if (body.batch) {
          if (!w.batchEntries) return { status: 404, body: { error_code: 'not_found', message: 'x' } };
          return ok(w.batchEntries);
        }
        const all = (w.queue?.books ?? []).concat([lbook('x9', { reason: 'current' })]);
        const books = (body.books ?? []).map((id) => all.find((b) => b.book_id === id)).filter((b): b is LabelBook => !!b);
        return ok({ entries: books.map((book) => ({ kind: 'book', book })), missing: (body.books ?? []).length - books.length });
      }
      if (p === '/api/v1/shelves') return ok({ items: w.shelves ?? [shelf(1), shelf(2), shelf(3), shelf(4), shelf(5)], total: 5 });
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  return { ...renderApp({ platform, modules: [module], route }), platform };
}

const rowTitles = () => screen.getAllByRole('checkbox').map((c) => c.getAttribute('aria-label'));

const threeGroups: LabelQueue = {
  last_printed_at: NOW - 5 * 86_400,
  books: [
    lbook('a', { progressive_number: 412 }, { unit: 4, row: 1, slot: 1 }),
    lbook('b', {}, { unit: 4, row: 2, slot: 1 }),
    lbook('m', { reason: 'moved', progressive_number: 87, printed: { label_code: 7, row: 2, printed_at: 1 } }, { unit: 9, row: 1, slot: 1 }),
    lbook('n', {}),
  ],
  rows: [lrow(12, 5), lrow(12, 6)],
};

describe('the queue', () => {
  it('groups_the_queue_in_three_sections_in_shelf_order', async () => {
    show({ queue: threeGroups });
    expect(await screen.findByRole('heading', { level: 1, name: 'Etichette' })).toBeInTheDocument();
    const heads = (await screen.findAllByRole('heading', { level: 2 })).map((h) => h.textContent);
    expect(heads).toEqual(['Senza etichetta', 'Spostati dopo la stampa', 'Senza posto', 'Ripiani nuovi']);
    const first = screen.getByRole('list', { name: 'Senza etichetta' });
    expect(within(first).getAllByRole('checkbox').map((c) => c.getAttribute('aria-label'))).toEqual([
      'Seleziona Libro a',
      'Seleziona Libro b',
    ]);
    expect(within(first).getByText('N. 412')).toBeInTheDocument();
    expect(within(first).getAllByText('nuovo numero')).toHaveLength(1);
    const none = screen.getByRole('list', { name: 'Senza posto' });
    expect(within(none).getByText('Non collocato')).toBeInTheDocument();
    const rows = screen.getByRole('list', { name: 'Ripiani nuovi' });
    expect(within(rows).getByText('Mobile 12 · ripiano 5')).toBeInTheDocument();
    expect(screen.getByText('12 · 6')).toBeInTheDocument();
    expect(screen.getByText(/^6 da stampare · ultima stampa il /)).toBeInTheDocument();
  });

  it('moved_rows_show_the_old_place_struck_through', async () => {
    show({ queue: threeGroups });
    const moved = await screen.findByRole('list', { name: 'Spostati dopo la stampa' });
    const old = within(moved).getByText('7 · 2');
    expect(old.tagName).toBe('S');
    expect(within(moved).getByText('era 7 · 2, ora 9 · 1, Mobile 9')).toBeInTheDocument();
    expect(within(moved).getByText('9 · 1')).toBeInTheDocument();
  });

  it('everything_starts_selected_and_groups_are_tristate', async () => {
    const user = userEvent.setup();
    show({ queue: threeGroups });
    await screen.findByRole('list', { name: 'Senza etichetta' });
    for (const c of screen.getAllByRole('checkbox')) {
      if (!/Libro n|Senza posto/.test(c.getAttribute('aria-label') ?? '')) expect(c).toBeChecked();
    }
    const group = screen.getByRole('checkbox', { name: 'Seleziona Senza etichetta' });
    await user.click(screen.getByRole('checkbox', { name: 'Seleziona Libro b' }));
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro b' })).not.toBeChecked();
    expect(group).toBePartiallyChecked();
    expect(group).toHaveAttribute('aria-checked', 'mixed');
    // A partly ticked group ticks completely, then clears.
    await user.click(group);
    expect(group).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro b' })).toBeChecked();
    await user.click(group);
    expect(group).not.toBeChecked();
    for (const t of ['a', 'b']) expect(screen.getByRole('checkbox', { name: `Seleziona Libro ${t}` })).not.toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro m' })).toBeChecked();
  });

  it('opens_the_rest_of_a_long_group', async () => {
    const user = userEvent.setup();
    const books = Array.from({ length: 6 }, (_, i) => lbook(`k${i}`, {}, { unit: 1, row: 1, slot: i + 1 }));
    show({ queue: { books, rows: [], last_printed_at: NOW } });
    const list = await screen.findByRole('list', { name: 'Senza etichetta' });
    expect(within(list).getAllByRole('checkbox')).toHaveLength(3);
    await user.click(screen.getByRole('button', { name: 'Altri 3' }));
    expect(within(screen.getByRole('list', { name: 'Senza etichetta' })).getAllByRole('checkbox')).toHaveLength(6);
  });

  it('filtering_by_unit_keeps_only_its_rows', async () => {
    const user = userEvent.setup();
    const queue: LabelQueue = {
      last_printed_at: NOW,
      books: [
        lbook('a', {}, { unit: 4, row: 1, slot: 1 }),
        lbook('b', {}, { unit: 4, row: 2, slot: 1 }),
        lbook('c', {}, { unit: 7, row: 1, slot: 1 }),
      ],
      rows: [lrow(4, 1), lrow(4, 2), lrow(7, 1)],
    };
    show({ queue });
    await screen.findByRole('list', { name: 'Senza etichetta' });
    await user.click(screen.getByRole('combobox', { name: 'Mobile' }));
    await user.click(await screen.findByRole('option', { name: '4 · Mobile 4' }));
    await user.click(await screen.findByRole('button', { name: 'Altri 1' }));
    // The label of each shelf comes before its books.
    await waitFor(() =>
      expect(rowTitles()).toEqual([
        'Seleziona Senza etichetta',
        'Seleziona Mobile 4 · ripiano 1',
        'Seleziona Libro a',
        'Seleziona Mobile 4 · ripiano 2',
        'Seleziona Libro b',
      ]),
    );
    expect(screen.queryByText('Ripiani nuovi')).not.toBeInTheDocument();
  });
});

describe('first use and empty queue', () => {
  const firstQueue: LabelQueue = {
    last_printed_at: null,
    books: [
      ...Array.from({ length: 3 }, (_, i) => lbook(`u1-${i}`, {}, { unit: 1, row: 1, slot: i + 1 })),
      lbook('u2', {}, { unit: 2, row: 1, slot: 1 }),
      lbook('u3', {}, { unit: 3, row: 1, slot: 1 }),
      lbook('u4', {}, { unit: 4, row: 1, slot: 1 }),
      lbook('u5', {}, { unit: 5, row: 1, slot: 1 }),
    ],
    rows: [lrow(1, 1)],
  };

  it('first_use_offers_the_units', async () => {
    const user = userEvent.setup();
    show({ queue: firstQueue });
    expect(await screen.findByRole('heading', { level: 2, name: 'Un mobile alla volta' })).toBeInTheDocument();
    expect(screen.getByText('7 libri e 1 ripiano senza etichetta · nessuna stampa finora')).toBeInTheDocument();
    const units = screen.getByRole('group', { name: 'Mobili da cui cominciare' });
    const buttons = within(units).getAllByRole('button');
    expect(buttons).toHaveLength(4);
    expect(within(buttons[0]!).getByText('Mobile 1')).toBeInTheDocument();
    expect(await within(buttons[0]!).findByText('Soggiorno · 3 ripiani')).toBeInTheDocument();
    expect(within(buttons[0]!).getByText('3 libri e 1 ripiano · 1 foglio')).toBeInTheDocument();
    expect(buttons[3]).toHaveTextContent('Altri 2 mobili');
    // Picking a unit is picking it in the filter: its shelf label comes first.
    await user.click(buttons[0]!);
    expect(buttons[0]).toHaveAttribute('aria-pressed', 'true');
    await waitFor(() => expect(rowTitles()[1]).toBe('Seleziona Mobile 1 · ripiano 1'));
    expect(screen.getAllByRole('checkbox')).toHaveLength(1 + 3); // the group box and three rows shown
    await user.click(buttons[3]!);
    expect(within(screen.getByRole('group', { name: 'Mobili da cui cominciare' })).getAllByRole('button')).toHaveLength(5);
  });

  it('empty_queue_says_everything_is_up_to_date', async () => {
    show({ queue: { books: [], rows: [], last_printed_at: NOW } });
    expect(await screen.findByText('Tutte le etichette sono a posto')).toBeInTheDocument();
    expect(screen.getByText(/Ristampa l'etichetta/)).toBeInTheDocument();
    expect(screen.getByText('Ultima stampa oggi')).toBeInTheDocument();
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument();
  });
});

describe('empty queue and the started sheet', () => {
  afterEach(() => writeDevice(DEFAULT_DEVICE));
  const emptyNow: LabelQueue = { books: [], rows: [], last_printed_at: NOW };

  it('empty_queue_shows_the_started_sheet', async () => {
    show({ queue: emptyNow, sheet: 47 });
    const line = await screen.findByText(/restano 19 caselle/);
    expect(line).toHaveTextContent('Sul foglio avviato Dorso · 38 × 21 mm restano 19 caselle');
    expect(line).toHaveTextContent('dalla 47');
    expect(screen.getByText('Ultima stampa oggi')).toBeInTheDocument();
  });

  it('empty_queue_without_a_started_sheet_has_no_line', async () => {
    show({ queue: emptyNow });
    expect(await screen.findByText('Tutte le etichette sono a posto')).toBeInTheDocument();
    expect(screen.queryByText(/Sul foglio avviato/)).not.toBeInTheDocument();
  });
});

describe('the queue, clearer', () => {
  it('unplaced_books_start_unticked', async () => {
    const user = userEvent.setup();
    show({ queue: threeGroups });
    const none = await screen.findByRole('list', { name: 'Senza posto' });
    const box = within(none).getByRole('checkbox', { name: 'Seleziona Libro n' });
    expect(box).not.toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Seleziona Senza posto' })).not.toBeChecked();
    expect(screen.getByText("Mettili prima su un ripiano: l'etichetta dirà dove vanno")).toBeInTheDocument();
    await user.click(box);
    expect(box).toBeChecked();
  });

  it('new_arrivals_start_ticked', async () => {
    const user = userEvent.setup();
    const arrivals = [lbook('z', {}, { unit: 4, row: 3, slot: 1 }), lbook('y', {})];
    show({ queue: threeGroups, afterPrint: { ...threeGroups, books: [...threeGroups.books, ...arrivals] } });
    await screen.findByRole('list', { name: 'Senza posto' });
    await user.click(screen.getByRole('checkbox', { name: 'Seleziona Libro b' }));
    await printQueue(user);
    // The refetch brings a placed book (ticked) and an unplaced one (unticked); earlier choices stay.
    await waitFor(() => expect(screen.getByRole('checkbox', { name: 'Seleziona Libro z' })).toBeInTheDocument());
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro z' })).toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro y' })).not.toBeChecked();
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro b' })).not.toBeChecked();
  });

  it('the_whole_row_toggles', async () => {
    const user = userEvent.setup();
    show({ queue: threeGroups });
    const box = await screen.findByRole('checkbox', { name: 'Seleziona Libro a' });
    const li = box.closest('li')!;
    await user.click(within(li).getByText('Libro a'));
    expect(box).not.toBeChecked();
    await user.click(li);
    expect(box).toBeChecked();
    // Clicking the box itself changes it once, not twice.
    await user.click(box);
    expect(box).not.toBeChecked();
  });

  it('rows_name_the_cabinet', async () => {
    show({ queue: threeGroups });
    const first = await screen.findByRole('list', { name: 'Senza etichetta' });
    const li = within(first).getByRole('checkbox', { name: 'Seleziona Libro a' }).closest('li')!;
    expect(within(li).getByText('Mobile 4')).toBeInTheDocument();
    expect(within(li).getByText('4 · 1')).toBeInTheDocument();
  });

  it('a_moved_row_is_read_once', async () => {
    show({ queue: threeGroups });
    const moved = await screen.findByRole('list', { name: 'Spostati dopo la stampa' });
    const li = within(moved).getByRole('checkbox').closest('li')!;
    expect(within(li).getAllByText(/era 7 · 2/)).toHaveLength(1);
    // The pieces drawn beside it are hidden from readers.
    expect(within(li).getByText('9 · 1').closest('[aria-hidden="true"]')).not.toBeNull();
  });

  it('the_first_use_card_counts_the_shelves', async () => {
    const queue: LabelQueue = {
      last_printed_at: null,
      books: Array.from({ length: 3 }, (_, i) => lbook(`c${i}`, {}, { unit: 1, row: 1, slot: i + 1 })),
      rows: [lrow(1, 1), lrow(1, 2)],
    };
    show({ queue });
    const units = await screen.findByRole('group', { name: 'Mobili da cui cominciare' });
    expect(within(units).getByText('3 libri e 2 ripiani · 1 foglio')).toBeInTheDocument();
  });
});

describe('filter hint and header', () => {
  it('filtered_hint_names_the_unit', async () => {
    const user = userEvent.setup();
    show({ queue: threeGroups });
    expect(await screen.findByText('In ordine di scaffale')).toBeInTheDocument();
    await user.click(screen.getByRole('combobox', { name: 'Mobile' }));
    await user.click(await screen.findByRole('option', { name: '4 · Mobile 4' }));
    expect(await screen.findByText('Mobile 4, in ordine di scaffale')).toBeInTheDocument();
  });

  it('calibrate_is_a_secondary_button', async () => {
    show({ queue: threeGroups });
    const button = await screen.findByRole('button', { name: 'Calibra la stampante' });
    expect(button.className).toMatch(/secondary/);
    expect(button.className).not.toMatch(/ghost/);
  });
});

describe('books from the library', () => {
  it('picked_books_still_work', async () => {
    show({ queue: { last_printed_at: NOW, books: [lbook('a', {}, { unit: 1, row: 1, slot: 1 })], rows: [] } }, '/labels?books=a,gone');
    expect(await screen.findByText('Scelti da Libri · 1')).toBeInTheDocument();
    expect(screen.getByText("1 etichetta non si può più rifare: il libro o il ripiano non c'è più.")).toBeInTheDocument();
  });

  it('books_from_the_library_view_replace_the_queue', async () => {
    const user = userEvent.setup();
    const queue: LabelQueue = {
      last_printed_at: NOW,
      books: [lbook('a', {}, { unit: 1, row: 2, slot: 1 }), lbook('b', {}, { unit: 1, row: 1, slot: 1 }), lbook('c', {})],
      rows: [lrow(1, 1)],
    };
    const { platform, router } = show({ queue }, '/labels?books=b,a');
    expect(await screen.findByText('Scelti da Libri · 2')).toBeInTheDocument();
    // One group, in the order asked; the queue and its shelves stay out.
    expect(screen.getAllByRole('heading', { level: 2 })).toHaveLength(1);
    expect(rowTitles()).toEqual(['Seleziona Da stampare', 'Seleziona Libro b', 'Seleziona Libro a']);
    expect(platform.calls.some((c) => c.path.startsWith('/api/v1/labels/queue'))).toBe(false);
    expect(platform.calls.find((c) => c.path === '/api/v1/labels/entries')?.body).toEqual({ books: ['b', 'a'] });
    expect(platform.calls.some((c) => c.path === '/api/v1/labels/books')).toBe(false);
    await user.click(screen.getByRole('button', { name: 'Torna alla coda' }));
    await screen.findByRole('list', { name: 'Senza etichetta' });
    expect(router.state.location.search).toBe('');
  });
});

describe('errors', () => {
  it('old_server_shows_the_update_message', async () => {
    show({ oldServer: true });
    expect(await screen.findByText('Queste etichette chiedono un server più recente. Chi gestisce il server lo aggiorna da Bookeeper Admin.')).toBeInTheDocument();
  });

  it('sheets_answering_404_show_the_old_server_message', async () => {
    show({ queue: threeGroups, oldSheets: true });
    expect(await screen.findByText('Queste etichette chiedono un server più recente. Chi gestisce il server lo aggiorna da Bookeeper Admin.')).toBeInTheDocument();
    expect(screen.queryByRole('meter')).not.toBeInTheDocument();
  });

  it('shows_the_error_state_when_the_queue_cannot_be_read', async () => {
    show({ failQueue: true });
    expect(await screen.findByRole('button', { name: /Riprova/ })).toBeInTheDocument();
  });
});

describe('sidebar entry', () => {
  it('nav_item_hidden_for_guests', async () => {
    show({ role: 'guest', queue: threeGroups }, '/labels');
    await screen.findByRole('heading', { level: 1, name: 'Etichette' });
    expect(screen.queryByRole('link', { name: /Etichette/ })).not.toBeInTheDocument();
  });

  it('badge_counts_the_queue', async () => {
    show({ role: 'member', queue: threeGroups }, '/labels');
    const link = await screen.findByRole('link', { name: /Etichette/ });
    expect(await within(link).findByText('6')).toBeInTheDocument();
    expect(link).toHaveAccessibleName(/6 etichette da stampare/);
    await act(async () => {});
  });
});

const printQueue = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.click(await screen.findByRole('button', { name: /^Anteprima/ }));
  await user.click(await screen.findByRole('button', { name: 'Salva finto' }));
  await user.click(await screen.findByRole('button', { name: 'Sì, tutte' }));
};

const stubReduced = (reduced: boolean) =>
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: reduced && q.includes('reduce'), media: q, addEventListener: vi.fn(), removeEventListener: vi.fn() }));

describe('printed rows leave the list', () => {
  afterEach(() => vi.unstubAllGlobals());

  it('printed_rows_fade_out_before_leaving', async () => {
    stubReduced(false);
    const user = userEvent.setup();
    show({ queue: threeGroups });
    // Watch the DOM: the fade lasts one `--bk-dur-fast`, too short to catch by polling.
    let fadedWhileListed = 0;
    const watch = new MutationObserver(() => {
      const leaving = document.querySelectorAll('li[data-leaving="true"]');
      if (leaving.length > 0) fadedWhileListed = Math.max(fadedWhileListed, leaving.length);
    });
    watch.observe(document.body, { subtree: true, attributes: true, childList: true });
    await printQueue(user);
    await waitFor(() => expect(screen.queryByRole('checkbox', { name: /Libro a/ })).toBeNull());
    watch.disconnect();
    expect(fadedWhileListed).toBeGreaterThan(0);
    expect(screen.queryByRole('checkbox', { name: /Libro a/ })).toBeNull();
  });

  it('changing_the_filter_does_not_fade_rows', async () => {
    stubReduced(false);
    const user = userEvent.setup();
    show({
      queue: {
        last_printed_at: NOW,
        books: [lbook('a', {}, { unit: 4, row: 1, slot: 1 }), lbook('c', {}, { unit: 7, row: 1, slot: 1 })],
        rows: [lrow(4, 1), lrow(7, 1)],
      },
    });
    await screen.findByRole('list', { name: 'Senza etichetta' });
    await user.click(await screen.findByRole('button', { name: /^Anteprima/ }));
    await user.click(await screen.findByRole('button', { name: 'Salva finto' }));
    await screen.findByText('Le hai stampate?');
    let faded = 0;
    const watch = new MutationObserver(() => {
      faded = Math.max(faded, document.querySelectorAll('li[data-leaving="true"]').length);
    });
    watch.observe(document.body, { subtree: true, attributes: true, childList: true });
    await user.click(screen.getByRole('combobox', { name: 'Mobile' }));
    await user.click(await screen.findByRole('option', { name: '4 · Mobile 4' }));
    await user.click(await screen.findByRole('button', { name: 'Non ancora' }));
    await act(async () => {
      await new Promise((r) => setTimeout(r, 250));
    });
    watch.disconnect();
    expect(faded).toBe(0);
  });

  it('reduced_motion_removes_printed_rows_at_once', async () => {
    stubReduced(true);
    const user = userEvent.setup();
    show({ queue: threeGroups });
    await printQueue(user);
    await waitFor(() => expect(screen.queryByRole('checkbox', { name: /Libro a/ })).toBeNull());
    expect(document.querySelector('[data-leaving="true"]')).toBeNull();
  });
});

describe('unit cards', () => {
  it('unit_cards_do_not_animate_colours', () => {
    const css = readFileSync(resolve(__dirname, 'LabelsPage.module.css'), 'utf8');
    const rule = /\.unit\s*\{[^}]*\}/.exec(css)?.[0] ?? '';
    expect(rule).not.toBe('');
    expect(rule).not.toMatch(/transition/);
    expect(css).not.toMatch(/\.unit\b[^{]*\{[^}]*transition/);
  });
});

describe('history and reprint', () => {
  it('reprinting_a_batch_keeps_its_order_and_counts_the_missing', async () => {
    const user = userEvent.setup();
    const old = fakeBatch({ id: 'old', status: 'answered', answered_by: 'Anna', count: 4, created_at: NOW - 5 * 86_400, first_cell: 1, can_undo: false });
    const entries: LabelEntry[] = [
      { kind: 'shelf', shelf: { shelf_id: 's2', shelf_name: 'Mobile 2', room_name: null, label_code: 2, rows: 3 } },
      { kind: 'row', row: lrow(2, 1) },
      { kind: 'book', book: lbook('z', {}, { unit: 2, row: 1, slot: 1 }) },
      { kind: 'book', book: lbook('a', {}, { unit: 2, row: 1, slot: 2 }) },
    ];
    const { platform, router } = show({ queue: threeGroups, batches: [old], batchEntries: { entries, missing: 2 } }, '/labels?tab=history');
    await user.click(await screen.findByRole('button', { name: 'Ristampa questo lotto' }));
    expect(router.state.location.search).toBe('?batch=old');
    expect(await screen.findByText(/^Stampa del .* · 4$/)).toBeInTheDocument();
    expect(screen.getByText('2 etichette non si possono più rifare: i libri o i ripiani non ci sono più.')).toBeInTheDocument();
    expect(screen.getAllByRole('heading', { level: 2 })).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: 'Altri 1' }));
    expect(rowTitles()).toEqual(['Seleziona Da stampare', 'Seleziona Mobile 2 · mobile', 'Seleziona Mobile 2 · ripiano 1', 'Seleziona Libro z', 'Seleziona Libro a']);
    expect(platform.calls.find((c) => c.path === '/api/v1/labels/entries')?.body).toEqual({ batch: 'old' });
    await user.click(screen.getByRole('button', { name: 'Torna alla coda' }));
    await screen.findByRole('list', { name: 'Senza etichetta' });
    expect(router.state.location.search).toBe('');
  });

  it('the_tab_is_in_the_address', async () => {
    const user = userEvent.setup();
    const { router } = show({ queue: threeGroups }, '/labels');
    await user.click(await screen.findByRole('tab', { name: 'Stampe fatte' }));
    expect(router.state.location.search).toBe('?tab=history');
    // The filter, the list and the bar belong to the first tab only.
    expect(screen.queryByRole('combobox', { name: 'Mobile' })).not.toBeInTheDocument();
    expect(screen.queryByRole('list', { name: 'Senza etichetta' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Anteprima/ })).not.toBeInTheDocument();
    expect(await screen.findByText('Nessuna stampa finora')).toBeInTheDocument();
    await user.click(screen.getByRole('tab', { name: /^Da stampare · 6$/ }));
    expect(router.state.location.search).toBe('');
    expect(await screen.findByRole('list', { name: 'Senza etichetta' })).toBeInTheDocument();
  });

  it('reply_goes_back_to_the_question', async () => {
    const user = userEvent.setup();
    const { router } = show({ queue: threeGroups, batches: [fakeBatch({ count: 3 })] }, '/labels?tab=history');
    await user.click(await screen.findByRole('button', { name: 'Rispondi' }));
    expect(router.state.location.search).toBe('');
    const question = await screen.findByTestId('pending-question');
    await waitFor(() => expect(question).toHaveFocus());
  });
});

describe('reprinting a cabinet', () => {
  const entries: LabelEntry[] = [
    { kind: 'shelf', shelf: { shelf_id: 's2', shelf_name: 'Mobile 2', room_name: null, label_code: 2, rows: 3 } },
    { kind: 'row', row: lrow(2, 1) },
    { kind: 'book', book: lbook('z', {}, { unit: 2, row: 1, slot: 1 }) },
    { kind: 'row', row: lrow(2, 2) },
    { kind: 'book', book: lbook('a', {}, { unit: 2, row: 2, slot: 1 }) },
  ];

  it('a_cabinet_can_be_reprinted_in_shelf_order', async () => {
    const user = userEvent.setup();
    const { platform, router } = show({ queue: threeGroups, shelfEntries: { entries, missing: 0, shelf_name: 'Mobile 2' } }, '/labels?shelf=s2&rows=1,2&what=books,rows,shelf');
    expect(await screen.findByText('Mobile 2, ripiani 1 e 2 · 5')).toBeInTheDocument();
    expect(platform.calls.find((c) => c.path === '/api/v1/labels/entries')?.body).toEqual({
      shelf: { shelf_id: 's2', rows: [1, 2], books: true, row_labels: true, shelf_label: true },
    });
    await user.click(screen.getByRole('button', { name: 'Altri 2' }));
    expect(rowTitles()).toEqual([
      'Seleziona Da stampare',
      'Seleziona Mobile 2 · mobile',
      'Seleziona Mobile 2 · ripiano 1',
      'Seleziona Libro z',
      'Seleziona Mobile 2 · ripiano 2',
      'Seleziona Libro a',
    ]);
    await user.click(screen.getByRole('button', { name: 'Torna alla coda' }));
    expect(router.state.location.search).toBe('');
  });

  it('every_row_is_the_default_and_the_title_says_so', async () => {
    show({ queue: threeGroups, shelfEntries: { entries, missing: 0, shelf_name: 'Mobile 2' } }, '/labels?shelf=s2');
    expect(await screen.findByText('Mobile 2 · 5')).toBeInTheDocument();
  });

  it('the_dialog_opens_from_the_address', async () => {
    const user = userEvent.setup();
    const { router } = show({ queue: threeGroups, shelfEntries: { entries, missing: 0, shelf_name: 'Mobile 2' } }, '/labels?reprint=s2');
    const dialog = await screen.findByRole('dialog', { name: 'Ristampa un mobile' });
    expect(within(dialog).getByRole('combobox', { name: 'Mobile' })).toHaveTextContent('2 · Mobile 2');
    await user.click(within(dialog).getByRole('button', { name: 'Annulla' }));
    expect(router.state.location.search).toBe('');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    // The button of the page opens it again, and Continue goes to the labels.
    await user.click(screen.getByRole('button', { name: 'Ristampa un mobile' }));
    expect(router.state.location.search).toBe('?reprint=s1');
    await user.click(await screen.findByRole('button', { name: 'Continua' }));
    await waitFor(() => expect(router.state.location.search).toBe('?shelf=s1&what=books,rows'));
  });

  it('a_library_without_cabinets_has_no_button', async () => {
    show({ queue: threeGroups, shelves: [] });
    await screen.findByRole('button', { name: 'Calibra la stampante' });
    expect(screen.queryByRole('button', { name: 'Ristampa un mobile' })).not.toBeInTheDocument();
  });
});
