import { act, cleanup, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { FakePlatform, RecordedCall } from '../../platform/testing';
import { ok } from '../../session/fixtures';
import { CODES, owned, shelfServer, unit, world, type ShelfWorld } from './shelfKit';
import { err, renderScan, scanPlatform } from './testkit';

const puts = (platform: FakePlatform) =>
  platform.fake.calls.filter((c) => c.method === 'PUT' && c.path.endsWith('/placement'));
const read = (platform: FakePlatform, text: string) => act(() => platform.scanner.emit({ text, format: 'data_matrix' }));

/** `BK:n` is book `bn`; the rest is the shelf server of the shelf tests. */
function labelServer(w: ShelfWorld) {
  return (c: RecordedCall) => {
    const path = c.path.split('?')[0]!;
    if (path === '/api/v1/labels/resolve') {
      const code = decodeURIComponent(c.path.split('code=')[1] ?? '');
      const n = /^BK:(\d+)$/.exec(code)?.[1];
      const b = n ? w.books.find((x) => x.id === `b${n}`) : undefined;
      return b ? ok({ kind: 'book', book_id: b.id, title: b.title }) : err(404, 'not_found');
    }
    const one = /^\/api\/v1\/books\/([^/]+)$/.exec(path);
    if (one && c.method === 'GET') {
      const b = w.books.find((x) => x.id === one[1]);
      return b ? ok(b) : err(404, 'not_found');
    }
    return undefined;
  };
}

function open(w: ShelfWorld, route: string) {
  const base = shelfServer(w);
  const labels = labelServer(w);
  const { platform } = scanPlatform({ ...base, extra: (c) => labels(c) ?? base.extra!(c) });
  renderScan(platform, route);
  return platform;
}

const withTwo = () => world({ shelves: [unit(), unit({ id: 's2', name: 'Studio', label_code: 9 })] });

describe('the row in the address', () => {
  it('query_starts_the_session_on_that_row', async () => {
    const platform = open(world(), '/scan/shelf?shelf=s1&row=2');
    expect(await screen.findByText('Libreria, ripiano 2')).toBeInTheDocument();
    expect(screen.queryByText('Scegli il mobile da riempire.')).toBeNull();
    expect(platform.fake.calls.length).toBeGreaterThan(0);
  });

  it('bad_query_falls_back_to_the_picker', async () => {
    for (const q of ['shelf=s1&row=3', 'shelf=s1&row=0', 'shelf=zz&row=1', 'shelf=s1&row=x']) {
      open(world(), `/scan/shelf?${q}`);
      expect(await screen.findByText('Scegli il mobile da riempire.')).toBeInTheDocument();
      cleanup();
    }
  });
});

describe('labels in the session', () => {
  it('book_label_places_the_book_on_the_row', async () => {
    const w = world();
    owned(w, 1);
    const platform = open(w, '/scan/shelf?shelf=s1&row=2');
    await screen.findByText('Libreria, ripiano 2');
    read(platform, 'BK:1');
    expect(await screen.findByText('Libro 1 · posto 1')).toBeInTheDocument();
    expect(puts(platform)[0]?.body).toEqual({ shelf_id: 's1', row_index: 1 });
    expect(screen.getByRole('status', { name: 'Libri collocati' })).toHaveTextContent('1 libro collocato');
  });

  it('moved_book_feedback_is_a_card_with_the_old_place_struck', async () => {
    const w = withTwo();
    owned(w, 1, { shelf_id: 's2', row_index: 0, slot_index: 3 });
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    read(platform, 'BK:1');
    const sub = (await screen.findByText(/l'etichetta va rifatta/)).closest('p')!;
    expect(sub).toHaveTextContent("9 · 1 → 1 · 1 · l'etichetta va rifatta");
    expect(sub.querySelector('s')).toHaveTextContent('9 · 1');
    expect(screen.getByText('Libro 1').tagName).toBe('P');
  });

  it('session_header_starts_with_the_location', async () => {
    open(world(), '/scan/shelf?shelf=s1&row=2');
    const where = (await screen.findByText('Libreria, ripiano 2')).closest('p')!;
    expect(where.textContent).toBe('1 · 2Libreria, ripiano 2');
  });

  it('fill_session_hint_mentions_the_label', async () => {
    open(world(), '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    expect(await screen.findByText("Inquadra l'etichetta o il codice a barre del libro")).toBeInTheDocument();
  });

  it('barcode_here_keeps_the_plain_line', async () => {
    const w = world();
    owned(w, 1, { shelf_id: 's1', row_index: 0, slot_index: 0 });
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    act(() => platform.scanner.emit({ text: CODES[0]!, format: 'ean_13' }));
    expect(await screen.findByText('Libro 1 è già qui · posto 1')).toBeInTheDocument();
    expect(screen.queryByText('Già su questo ripiano')).toBeNull();
    expect(puts(platform)).toHaveLength(0);
  });

  it('label_here_is_a_card', async () => {
    const w = world();
    owned(w, 1, { shelf_id: 's1', row_index: 0, slot_index: 0 });
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    read(platform, 'BK:1');
    expect(await screen.findByText('Già su questo ripiano')).toBeInTheDocument();
    expect(screen.getByText('Libro 1').tagName).toBe('P');
    expect(screen.queryByText(/è già qui/)).toBeNull();
    expect(puts(platform)).toHaveLength(0);
  });

  it('row_label_in_a_session_warns', async () => {
    const w = world();
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    read(platform, 'SH:1.2');
    expect(await screen.findByText("È l'etichetta di un ripiano: finisci prima questo.")).toBeInTheDocument();
    expect(puts(platform)).toHaveLength(0);
  });

  it('a_cabinet_label_while_filling_is_refused', async () => {
    const w = world();
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    read(platform, 'SH:12');
    expect(await screen.findByText("È l'etichetta di un ripiano: finisci prima questo.")).toBeInTheDocument();
    expect(puts(platform)).toHaveLength(0);
  });

  it('undo_reverts_a_label_placement', async () => {
    const user = userEvent.setup();
    const w = withTwo();
    owned(w, 1, { shelf_id: 's2', row_index: 0, slot_index: 3 });
    const platform = open(w, '/scan/shelf?shelf=s1&row=1');
    await screen.findByText('Libreria, ripiano 1');
    read(platform, 'BK:1');
    await screen.findByText(/l'etichetta va rifatta/);
    await user.click(screen.getByRole('button', { name: "Annulla l'ultimo" }));
    expect(await screen.findByText('Annullato: Libro 1')).toBeInTheDocument();
    await waitFor(() => expect(w.placed['b1']).toEqual({ shelf_id: 's2', row_index: 0, slot_index: 3 }));
  });
});
