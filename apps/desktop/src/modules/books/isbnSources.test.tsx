import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { installIntersectionObserver } from './testkit';
import { ok } from '../../session/fixtures';
import { failureDelay } from './useIsbnLookup';
import { ISBN, METADATA, lookUp, openGroup, openNewBook, renderWithWrites, sent } from './writeKit';

beforeEach(() => {
  localStorage.clear();
  installIntersectionObserver();
});
afterEach(() => vi.unstubAllGlobals());

const REPORT = `GET /api/v1/lookup/isbn/${ISBN}/report`;
const providers = (google: string) => [
  { id: 'sbn', status: 'empty' },
  { id: 'google-books', status: google },
  { id: 'open-library', status: 'found' },
  { id: 'loc', status: 'not_configured' },
];

describe('the sources box in the ISBN step', () => {
  it('the_sources_box_shows_under_a_found_book', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata: METADATA, providers: providers('found') }) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByRole('heading', { name: 'Fonti' })).toBeInTheDocument();
    const rows = screen.getAllByRole('listitem').filter((li) => li.getAttribute('aria-label')?.includes(': '));
    expect(rows.map((r) => r.getAttribute('aria-label'))).toEqual([
      'SBN (catalogo nazionale): nessun dato',
      'Google Books: trovato',
      'Open Library: trovato',
      'Library of Congress: chiave da configurare',
    ]);
    expect(screen.queryByRole('button', { name: 'Riprova le fonti' })).toBeNull();
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('Il nome della rosa');
  });

  it('the_notice_names_no_sources_when_the_box_shows', async () => {
    const metadata = { ...METADATA, sources: ['sbn', 'loc'] };
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata, providers: providers('empty') }) });
    await openNewBook();
    await lookUp();
    const note = await screen.findByText('Dati trovati. Controllali prima di salvare.');
    expect(note.textContent).not.toMatch(/Library of Congress|SBN/);
    expect(screen.getByRole('heading', { name: 'Fonti' })).toBeInTheDocument();
  });

  it('not_found_with_a_failed_source_says_to_retry_later', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata: null, providers: providers('rate_limited') }) });
    await openNewBook();
    await lookUp();
    expect(
      await screen.findByText('Le fonti che hanno risposto non conoscono questo ISBN. Riprova più tardi, o compila i dati a mano.'),
    ).toBeInTheDocument();
    expect(screen.getByLabelText('Google Books: limite raggiunto')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Riprova le fonti' })).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('');
  });

  it('not_found_with_every_source_answered', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata: null, providers: providers('empty') }) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByText('Nessuna fonte conosce questo ISBN. Compila i dati a mano.')).toBeInTheDocument();
    expect(screen.queryByText(/Riprova più tardi/)).toBeNull();
  });

  it('retry_asks_fresh', async () => {
    let calls = 0;
    const { platform } = renderWithWrites({ books: [] }, {
      [REPORT]: () => {
        calls += 1;
        return calls === 1
          ? ok({ metadata: null, providers: providers('timeout') })
          : ok({ metadata: METADATA, providers: providers('found') });
      },
    });
    await openNewBook();
    await lookUp();
    await userEvent.click(await screen.findByRole('button', { name: 'Riprova le fonti' }));
    await waitFor(() => expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('Il nome della rosa'));
    const reqs = sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`);
    expect(reqs).toHaveLength(2);
    expect(reqs[0]!.path).not.toContain('fresh');
    expect(reqs[1]!.path).toContain('fresh=true');
    expect(within(screen.getByRole('dialog')).queryByRole('button', { name: 'Riprova le fonti' })).toBeNull();
  });

  /** A report route whose second answer (the retry) waits until `release()` is called. */
  function slowRetry() {
    let calls = 0;
    let release = () => {};
    const gate = new Promise<void>((r) => { release = r; });
    const route = () => {
      calls += 1;
      if (calls === 1) return ok({ metadata: null, providers: providers('timeout') });
      // The fake transport awaits whatever the handler returns.
      return gate.then(() => ok({ metadata: METADATA, providers: providers('found') })) as unknown as ReturnType<typeof ok>;
    };
    return { route, release: () => release() };
  }

  it('a_retry_answering_after_save_and_add_another_is_ignored', async () => {
    const slow = slowRetry();
    const { platform } = renderWithWrites({ books: [] }, { [REPORT]: slow.route });
    await openNewBook();
    await lookUp();
    await userEvent.click(await screen.findByRole('button', { name: 'Riprova le fonti' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Titolo' }), 'Dune');
    await userEvent.click(screen.getByRole('button', { name: 'Salva e aggiungi un altro' }));
    await waitFor(() => expect(sent(platform, 'POST', '/api/v1/books')).toHaveLength(1));
    const dialog = await screen.findByRole('dialog', { name: 'Nuovo libro' });
    expect(await within(dialog).findByRole('textbox', { name: 'ISBN' })).toHaveValue('');
    slow.release();
    await new Promise((r) => setTimeout(r, 50));
    expect(within(dialog).queryByRole('heading', { name: 'Fonti' })).toBeNull();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Inserisci a mano' }));
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('');
  });

  it('what_is_typed_while_a_retry_runs_stays', async () => {
    const slow = slowRetry();
    renderWithWrites({ books: [] }, { [REPORT]: slow.route });
    await openNewBook();
    await lookUp();
    await userEvent.click(await screen.findByRole('button', { name: 'Riprova le fonti' }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Titolo' }), 'Dune');
    slow.release();
    await waitFor(() => expect(screen.getByLabelText('Google Books: trovato')).toBeInTheDocument());
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('Dune');
  });
});

describe('sources arriving while the search goes on', () => {
  const answers = (...list: unknown[]) => {
    let n = 0;
    return () => ok(list[Math.min(n++, list.length - 1)]);
  };
  const first = { metadata: { ...METADATA, publisher: null, page_count: null }, complete: false, providers: [
    { id: 'sbn', status: 'found' }, { id: 'dnb', status: 'pending' },
  ] };
  const later = { metadata: METADATA, complete: true, providers: [
    { id: 'sbn', status: 'found' }, { id: 'dnb', status: 'found' },
  ] };

  it('pending_sources_show_waiting_then_their_outcome', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: answers(first, later) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa')).toBeInTheDocument();
    expect(await screen.findByLabelText('Deutsche Nationalbibliothek: trovato', {}, { timeout: 3000 })).toBeInTheDocument();
  });

  it('the_form_fills_on_the_first_metadata', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: answers(first, later) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa')).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('Il nome della rosa');
  });

  it('later_arrivals_fill_only_untouched_empty_fields', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: answers(first, later) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa')).toBeInTheDocument();
    const title = screen.getByRole('textbox', { name: 'Titolo' });
    await userEvent.clear(title);
    await userEvent.type(title, 'Dune');
    await screen.findByLabelText('Deutsche Nationalbibliothek: trovato', {}, { timeout: 3000 });
    expect(title).toHaveValue('Dune');
    await openGroup('Edizione');
    await waitFor(() => expect(screen.getByRole('textbox', { name: 'Editore' })).toHaveValue('Bompiani'));
  });

  it('an_old_server_without_complete_stops_after_one_call', async () => {
    const { platform } = renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata: METADATA, providers: providers('found') }) });
    await openNewBook();
    await lookUp();
    await screen.findByRole('heading', { name: 'Fonti' });
    await new Promise((r) => setTimeout(r, 900));
    expect(sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`)).toHaveLength(1);
    expect(sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`)[0]!.path).toContain('partial=true');
  });

  it('closing_the_dialog_stops_the_polling', async () => {
    const { platform } = renderWithWrites({ books: [] }, { [REPORT]: answers(first) });
    await openNewBook();
    await lookUp();
    await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa');
    await userEvent.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const count = sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`).length;
    await new Promise((r) => setTimeout(r, 1000));
    expect(sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`)).toHaveLength(count);
  });

  it('new_sources_have_their_names', async () => {
    const metadata = { ...METADATA, sources: ['dnb', 'bnf', 'bne'] };
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata, providers: [{ id: 'dnb', status: 'empty' }, ...providers('empty')] }) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByLabelText('Deutsche Nationalbibliothek: nessun dato')).toBeInTheDocument();
    expect(screen.getByText('Dati trovati. Controllali prima di salvare.')).toBeInTheDocument();
  });

  it('editing_the_isbn_drops_the_old_box', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: answers(first) });
    await openNewBook();
    await lookUp();
    await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa');
    await userEvent.type(screen.getByRole('textbox', { name: 'ISBN-13' }), '1');
    await waitFor(() => expect(screen.queryByLabelText('Deutsche Nationalbibliothek: in attesa')).toBeNull());
    expect(screen.queryByRole('heading', { name: 'Fonti' })).toBeNull();
  });

  it('failing_polls_back_off_and_stop_after_ten', async () => {
    expect([1, 2, 3, 4, 5, 9].map(failureDelay)).toEqual([400, 800, 1600, 3000, 3000, 3000]);
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      let n = 0;
      const route = () => (n++ === 0 ? ok(first) : { status: 0, body: { error_code: 'network', message: 'x' } });
      const { platform } = renderWithWrites({ books: [] }, { [REPORT]: route });
      await openNewBook();
      await lookUp();
      await screen.findByLabelText('Deutsche Nationalbibliothek: in attesa');
      await vi.advanceTimersByTimeAsync(400 + 800 + 1600 + 3000 * 7 + 500);
      expect(await screen.findByText(/Impossibile raggiungere il server/)).toBeInTheDocument();
      expect(screen.getByRole('button', { name: 'Riprova' })).toBeInTheDocument();
      expect(sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`)).toHaveLength(11);
      await vi.advanceTimersByTimeAsync(10000);
      expect(sent(platform, 'GET', `/api/v1/lookup/isbn/${ISBN}/report`)).toHaveLength(11);
    } finally {
      vi.useRealTimers();
    }
  });
});
