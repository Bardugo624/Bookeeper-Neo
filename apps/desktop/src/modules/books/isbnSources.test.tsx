import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { installIntersectionObserver } from './testkit';
import { ok } from '../../session/fixtures';
import { ISBN, METADATA, lookUp, openNewBook, renderWithWrites, sent } from './writeKit';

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

  it('the_sources_box_explains_not_found', async () => {
    renderWithWrites({ books: [] }, { [REPORT]: () => ok({ metadata: null, providers: providers('rate_limited') }) });
    await openNewBook();
    await lookUp();
    expect(await screen.findByText(/Nessun fornitore conosce questo ISBN/)).toBeInTheDocument();
    expect(screen.getByLabelText('Google Books: limite raggiunto')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Riprova le fonti' })).toBeInTheDocument();
    expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('');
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
});
