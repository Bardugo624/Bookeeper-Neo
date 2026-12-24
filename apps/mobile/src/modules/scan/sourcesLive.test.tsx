import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { FakePlatform } from '../../platform/testing';
import { ok } from '../../session/fixtures';
import { ISBN13, meta, renderScan, scanPlatform, type Server } from './testkit';

const ids = ['google-books', 'open-library'];
const report = (metadata: unknown, statuses: Record<string, string>, complete?: boolean) =>
  ok({
    metadata,
    providers: Object.entries(statuses).map(([id, status]) => ({ id, status })),
    ...(complete === undefined ? {} : { complete }),
  });
const reportCalls = (platform: FakePlatform) => platform.fake.calls.filter((c) => c.path.includes('/report'));

async function start(s: Server = {}) {
  const { platform } = scanPlatform(s);
  renderScan(platform);
  await screen.findByText('Inquadra il codice a barre sul retro del libro');
  act(() => platform.scanner.emit({ text: ISBN13, format: 'ean_13' }));
  return platform;
}
const labels = (dialog: HTMLElement) =>
  within(dialog)
    .getAllByRole('listitem')
    .map((r) => r.getAttribute('aria-label'));

describe('the sources fill in as they answer', () => {
  it('pending_sources_show_waiting_then_their_outcome', async () => {
    let n = 0;
    const platform = await start({
      extra: (c) => {
        if (!c.path.includes('/report')) return undefined;
        n += 1;
        return n === 1
          ? report(meta(), { 'google-books': 'found', 'open-library': 'pending' }, false)
          : report(meta(), { 'google-books': 'found', 'open-library': 'empty' }, true);
      },
    });
    const dialog = await screen.findByRole('dialog');
    await waitFor(() => expect(labels(dialog)).toEqual(['Google Books: trovato', 'Open Library: in attesa']));
    await waitFor(() => expect(labels(dialog)).toEqual(['Google Books: trovato', 'Open Library: nessun dato']));
    expect(reportCalls(platform)).toHaveLength(2);
    expect(reportCalls(platform)[0]?.path).toContain('partial=true');
  });

  it('the_retry_button_is_a_finger_wide', async () => {
    await start({ extra: (c) => (c.path.includes('/report') ? report(meta(), { 'google-books': 'found', 'open-library': 'error' }, true) : undefined) });
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByRole('button', { name: /Riprova/ })).toHaveClass('retryTouch');
  });

  it('identical_partial_answers_keep_the_polling_going', async () => {
    let n = 0;
    const platform = await start({
      extra: (c) => {
        if (!c.path.includes('/report')) return undefined;
        n += 1;
        return n <= 2
          ? report(meta(), { 'google-books': 'found', 'open-library': 'pending' }, false)
          : report(meta(), { 'google-books': 'found', 'open-library': 'empty' }, true);
      },
    });
    const dialog = await screen.findByRole('dialog');
    await waitFor(() => expect(labels(dialog)).toEqual(['Google Books: trovato', 'Open Library: nessun dato']), { timeout: 3000 });
    expect(reportCalls(platform)).toHaveLength(3);
  });

  it('the_sheet_shows_the_book_on_the_first_metadata', async () => {
    let n = 0;
    const platform = await start({
      extra: (c) => {
        if (!c.path.includes('/report')) return undefined;
        n += 1;
        if (n === 1) return report(null, Object.fromEntries(ids.map((i) => [i, 'pending'])), false);
        if (n === 2) return report(meta(), { 'google-books': 'found', 'open-library': 'pending' }, false);
        return report(meta(), { 'google-books': 'found', 'open-library': 'found' }, true);
      },
    });
    const dialog = await screen.findByRole('dialog');
    // No book yet: the sheet is still looking, not "none".
    expect(within(dialog).queryByText('Nessun risultato')).toBeNull();
    expect(await within(dialog).findByText('Jane Austen')).toBeInTheDocument();
    expect(labels(dialog)).toContain('Open Library: in attesa');
    await waitFor(() => expect(labels(dialog)).toContain('Open Library: trovato'));
    expect(reportCalls(platform)).toHaveLength(3);
  });

  it('an_old_server_without_complete_stops_after_one_call', async () => {
    const platform = await start({
      extra: (c) => (c.path.includes('/report') ? report(meta(), { 'google-books': 'found' }) : undefined),
    });
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText('Jane Austen');
    await new Promise((r) => setTimeout(r, 1000));
    expect(reportCalls(platform)).toHaveLength(1);
  });

  it('closing_the_sheet_stops_the_polling', async () => {
    const user = userEvent.setup();
    const platform = await start({
      extra: (c) =>
        c.path.includes('/report') ? report(meta(), { 'google-books': 'found', 'open-library': 'pending' }, false) : undefined,
    });
    const dialog = await screen.findByRole('dialog');
    await within(dialog).findByText('Jane Austen');
    // Still polling: the same partial answer keeps coming.
    await waitFor(() => expect(reportCalls(platform).length).toBeGreaterThanOrEqual(3), { timeout: 3000 });
    await user.keyboard('{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    const seen = reportCalls(platform).length;
    await new Promise((r) => setTimeout(r, 1000));
    expect(reportCalls(platform).length).toBe(seen);
  });

  it('new_sources_have_their_names', async () => {
    const platform = await start({
      extra: (c) =>
        c.path.includes('/report')
          ? report(meta(), { dnb: 'found', bnf: 'empty', bne: 'empty' }, true)
          : undefined,
    });
    const dialog = await screen.findByRole('dialog');
    await waitFor(() =>
      expect(labels(dialog)).toEqual([
        'Deutsche Nationalbibliothek: trovato',
        'Bibliothèque nationale de France: nessun dato',
        'Biblioteca Nacional de España: nessun dato',
      ]),
    );
    expect(platform).toBeTruthy();
  });
});
