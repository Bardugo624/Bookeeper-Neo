import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { FakePlatform } from '../../platform/testing';
import { ok } from '../../session/fixtures';
import { err, renderScan, scanPlatform, type Server } from './testkit';

const ROW = {
  kind: 'row',
  shelf_id: 's9',
  shelf_name: 'Libreria grande',
  room_name: 'Soggiorno',
  label_code: 12,
  row: 3,
  book_count: 23,
};

async function start(s: Server = {}, over: { online?: boolean } = {}) {
  const { platform } = scanPlatform(s, over);
  const view = renderScan(platform);
  await screen.findByText('Inquadra il codice a barre sul retro del libro');
  return { ...view, platform };
}
const read = (platform: FakePlatform, text: string) => act(() => platform.scanner.emit({ text, format: 'data_matrix' }));
const resolving = (resolve: Server['extra']): Server => ({
  extra: (c) => (c.path.startsWith('/api/v1/labels/resolve') ? resolve!(c) : undefined),
});

describe('label codes in the scan', () => {
  it('book_label_opens_the_book', async () => {
    const { platform, router } = await start(resolving(() => ok({ kind: 'book', book_id: 'b7', title: 'Dune' })));
    read(platform, 'BK:412');
    await waitFor(() => expect(router.state.location.pathname).toBe('/books/b7'));
    expect(platform.fake.calls.some((c) => c.path === '/api/v1/labels/resolve?code=BK%3A412')).toBe(true);
  });

  it('row_label_opens_the_row_sheet', async () => {
    const user = userEvent.setup();
    const { platform, router } = await start(resolving(() => ok(ROW)));
    read(platform, 'SH:12.3');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('12 · 3')).toBeInTheDocument();
    expect(within(dialog).getByText('Ripiano')).toBeInTheDocument();
    expect(within(dialog).getByText('Libreria grande, ripiano 3')).toBeInTheDocument();
    expect(within(dialog).getByText('Soggiorno · 23 libri')).toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: 'Riempi questo ripiano' }));
    await waitFor(() => expect(router.state.location.pathname).toBe('/scan/shelf'));
    expect(router.state.location.search).toBe('?shelf=s9&row=3');
  });

  it('opens the books of the shelf', async () => {
    const user = userEvent.setup();
    const { platform, router } = await start(resolving(() => ok(ROW)));
    read(platform, 'SH:12.3');
    await user.click(await screen.findByRole('button', { name: 'Vedi i libri' }));
    await waitFor(() => expect(router.state.location.pathname).toBe('/shelves/s9'));
  });

  it('guests_do_not_see_fill_this_shelf', async () => {
    const { platform } = await start({ ...resolving(() => ok(ROW)), role: 'guest' });
    read(platform, 'SH:12.3');
    expect(await screen.findByRole('button', { name: 'Vedi i libri' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Riempi questo ripiano' })).toBeNull();
  });

  it('unknown_label_says_so', async () => {
    const { platform } = await start(resolving(() => err(404, 'not_found')));
    read(platform, 'BK:412');
    expect(await screen.findByText('Nessun libro con il numero 412')).toBeInTheDocument();
  });

  it('says a shelf is gone', async () => {
    const { platform } = await start(resolving(() => err(404, 'not_found')));
    read(platform, 'SH:12.3');
    expect(await screen.findByText("Questo ripiano non c'è più")).toBeInTheDocument();
  });

  it('offline_label_says_a_connection_is_needed', async () => {
    const { platform } = await start(resolving(() => ok(ROW)), { online: false });
    read(platform, 'SH:12.3');
    expect(await screen.findByText('Serve la rete per leggere le etichette.')).toBeInTheDocument();
    expect(platform.fake.calls.some((c) => c.path.startsWith('/api/v1/labels/resolve'))).toBe(false);
  });

  const CAB = (rows: number) => ({
    kind: 'shelf',
    shelf_id: 's9',
    shelf_name: 'Libreria grande',
    room_name: 'Soggiorno',
    label_code: 12,
    rows,
    book_count: 142,
  });

  it('a_cabinet_label_opens_the_cabinet', async () => {
    const user = userEvent.setup();
    const { platform, router } = await start(resolving(() => ok(CAB(6))));
    read(platform, 'SH:12');
    const dialog = await screen.findByRole('dialog');
    expect(await within(dialog).findByText('Libreria grande')).toBeInTheDocument();
    expect(within(dialog).getByText('12')).toBeInTheDocument();
    expect(within(dialog).getByText('Soggiorno · 6 ripiani · 142 libri')).toBeInTheDocument();
    await user.click(within(dialog).getByRole('button', { name: 'Riempi il ripiano 3' }));
    await waitFor(() => expect(router.state.location.pathname).toBe('/scan/shelf'));
    expect(router.state.location.search).toBe('?shelf=s9&row=3');
  });

  it('opens the cabinet page', async () => {
    const user = userEvent.setup();
    const { platform, router } = await start(resolving(() => ok(CAB(6))));
    read(platform, 'SH:12');
    await user.click(await screen.findByRole('button', { name: 'Apri il mobile' }));
    await waitFor(() => expect(router.state.location.pathname).toBe('/shelves/s9'));
  });

  it('guests_cannot_fill', async () => {
    const { platform } = await start({ ...resolving(() => ok(CAB(6))), role: 'guest' });
    read(platform, 'SH:12');
    expect(await screen.findByRole('button', { name: 'Apri il mobile' })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Riempi il ripiano/ })).toBeNull();
    expect(screen.queryByText('Riempi un ripiano')).toBeNull();
  });

  it('an_unknown_cabinet', async () => {
    const { platform } = await start(resolving(() => err(404, 'not_found')));
    read(platform, 'SH:12');
    expect(await screen.findByText('Nessun mobile con questo numero.')).toBeInTheDocument();
  });

  it('twelve_shelves', async () => {
    const { platform } = await start(resolving(() => ok(CAB(12))));
    read(platform, 'SH:12');
    const dialog = await screen.findByRole('dialog');
    const buttons = await within(dialog).findAllByRole('button', { name: /^Riempi il ripiano \d+$/ });
    expect(buttons).toHaveLength(12);
    expect(buttons[11]).toHaveAccessibleName('Riempi il ripiano 12');
  });
});
