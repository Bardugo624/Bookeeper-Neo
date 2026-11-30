import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { MockData } from '../../../bridge';
import { rossi } from '../../../list/sample';
import { renderRoutes } from '../../../shell/testing';
import { KeysArea } from './KeysArea';

const account = { displayName: 'Marta Rossi', role: 'owner' as const, libraryName: 'Libreria Rossi' };
const withAccount = () => ({ ...rossi(), account });

const routes = [{ path: '/server/:id/keys', element: <KeysArea /> }];
const open = (data: Partial<MockData> = {}) =>
  renderRoutes(routes, '/server/rossi/keys', {
    data: {
      servers: [withAccount()],
      googleKey: { status: 'invalid', last4: 'k3Qa', editable: true },
      sourceStats: [
        { id: 'sbn', configured: true, calls: 10, found: 8, failed: 0, avgMs: 1200, pausedUntil: null },
        { id: 'open-library', configured: true, calls: 10, found: 8, failed: 0, avgMs: 800, pausedUntil: null },
      ],
      ...data,
    },
  });

const typeKey = async (value = 'AIzaNewKey1234') => {
  await userEvent.type(await screen.findByLabelText('Nuova chiave'), value);
  return userEvent.click(screen.getByRole('button', { name: 'Prova e salva' }));
};

describe('KeysArea', () => {
  it('shows_the_status_and_last_four', async () => {
    open();
    expect(await screen.findByText('Non vale più')).toBeInTheDocument();
    expect(screen.getByText('chiave …k3Qa')).toBeInTheDocument();
    expect(screen.getByText(/Google risponde “chiave non valida”/)).toBeInTheDocument();
    expect(screen.getByText('Le chiavi restano sul server. Qui vedi solo le ultime quattro lettere.')).toBeInTheDocument();
  });

  it('ok_saves', async () => {
    const { bridge } = open();
    await typeKey();
    expect(await screen.findByText('Provata e salvata.')).toBeInTheDocument();
    expect(bridge.calls.find((c) => c.method === 'googleKeySave')?.args).toEqual(['rossi', 'AIzaNewKey1234', false]);
    expect(await screen.findByText('chiave …1234')).toBeInTheDocument();
  });

  it('invalid_is_not_saved', async () => {
    open({ googleKeySave: { status: 'invalid_key', saved: false } });
    await typeKey();
    expect(await screen.findByText('Google dice che non vale: non l’ho salvata.')).toBeInTheDocument();
    expect(screen.getByText('chiave …k3Qa')).toBeInTheDocument();
  });

  it('quota_is_saved_with_the_note', async () => {
    open({ googleKeySave: { status: 'quota', saved: true } });
    await typeKey();
    expect(await screen.findByText('Salvata. Google ha finito la quota di oggi: la chiave è giusta.')).toBeInTheDocument();
  });

  it('unreachable_asks_to_force', async () => {
    const { bridge } = open({ googleKeySave: { status: 'unreachable', saved: false } });
    await typeKey();
    expect(await screen.findByText('Google non risponde. La salvo lo stesso?')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Salva lo stesso' }));
    await waitFor(() => expect(bridge.calls.filter((c) => c.method === 'googleKeySave').map((c) => c.args[2])).toEqual([false, true]));
  });

  it('remove_asks_a_plain_confirmation', async () => {
    const { bridge } = open();
    await userEvent.click(await screen.findByRole('button', { name: 'Togli la chiave' }));
    const dialog = await screen.findByRole('dialog');
    expect(bridge.calls.some((c) => c.method === 'googleKeyRemove')).toBe(false);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Togli la chiave' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'googleKeyRemove')).toBe(true));
    expect(await screen.findByText('Nessuna chiave')).toBeInTheDocument();
  });

  it('not_editable_explains', async () => {
    open({ googleKey: { status: 'active', last4: null, editable: false } });
    expect(await screen.findByText('Questo server legge la chiave da un’altra parte: la cambi dove l’hai messa.')).toBeInTheDocument();
    expect(screen.queryByLabelText('Nuova chiave')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Togli la chiave' })).not.toBeInTheDocument();
  });

  it('stats_need_an_account', async () => {
    const withStats = open();
    expect(await screen.findByText('risponde · 1,2 s')).toBeInTheDocument();
    expect(screen.getByText('risponde · 0,8 s')).toBeInTheDocument();
    withStats.unmount();

    const { bridge } = open({ servers: [rossi()] });
    expect(await screen.findByText('Open Library')).toBeInTheDocument();
    expect(screen.getByText('Library of Congress')).toBeInTheDocument();
    expect(screen.queryByText(/^risponde/)).not.toBeInTheDocument();
    expect(bridge.calls.some((c) => c.method === 'sourceStats')).toBe(false);
  });
});
