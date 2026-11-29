import { useState } from 'react';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import type { SheetItem } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import type { AppModule } from '../../app/types';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { DEVICE_KEY, readDevice, writeDevice, DEFAULT_DEVICE } from './labelsDevice';
import { SheetBar, type SavedSheet } from './SheetBar';

const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

afterEach(() => window.localStorage.clear());

const books = (n: number): SheetItem[] => Array.from({ length: n }, (_, i) => ({ book: `b${i}` }));

function Harness({ items, initial }: { items: SheetItem[]; initial?: SavedSheet }) {
  const [saved, setSaved] = useState<SavedSheet | null>(initial ?? null);
  return <SheetBar items={items} saved={saved} onPreview={() => undefined} onSavedDone={() => setSaved(null)} />;
}

function show(ui: React.ReactElement, calls: { path: string; body: unknown }[] = []) {
  const mod: AppModule = { id: 't', routes: [{ path: '/t', element: ui }] };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const p = new URL(r.path, 'http://x').pathname;
      if (p === '/api/v1/me') return ok(ME);
      if (p === '/api/v1/labels/printed') {
        calls.push({ path: p, body: r.body });
        return { status: 204, body: null };
      }
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  return renderApp({ platform, modules: [mod], route: '/t' });
}

describe('SheetBar', () => {
  it('meter_follows_the_selection', async () => {
    writeDevice({ ...DEFAULT_DEVICE, nextCell: { ...DEFAULT_DEVICE.nextCell, dorso: 25 } });
    const view = show(<Harness items={books(22)} />);
    const meter = await screen.findByRole('meter');
    expect(meter).toHaveAttribute('aria-valuetext', '46 di 65 caselle');
    expect(screen.getByText('22 etichette, dalla casella 25')).toBeInTheDocument();
    expect(screen.getByText('Ne mancano 19 per finire il foglio')).toBeInTheDocument();
    view.unmount();
    show(<Harness items={books(10)} />);
    expect((await screen.findByRole('meter')).getAttribute('aria-valuetext')).toBe('34 di 65 caselle');
  });

  it('format_choice_is_remembered', async () => {
    const user = userEvent.setup();
    show(<Harness items={books(3)} />);
    await user.click(await screen.findByRole('combobox', { name: 'Formato' }));
    await user.click(await screen.findByRole('option', { name: /Grande · 48 × 25 mm · 44 per foglio/ }));
    await waitFor(() => expect(readDevice().format).toBe('grande'));
    expect(JSON.parse(window.localStorage.getItem(DEVICE_KEY) ?? '{}').format).toBe('grande');
    expect(screen.getByRole('meter')).toHaveAttribute('aria-valuetext', '3 di 44 caselle');
  });

  const saved: SavedSheet = { fileName: 'etichette-2026-11-28.pdf', count: 3, firstCell: 25, items: [{ book: 'a' }, { book: 'b' }, { row: { label_code: 12, row: 3 } }] };

  it('printed_yes_records_and_advances', async () => {
    const user = userEvent.setup();
    const calls: { path: string; body: unknown }[] = [];
    show(<Harness items={[]} initial={saved} />, calls);
    expect(await screen.findByText('Le hai stampate?')).toBeInTheDocument();
    expect(screen.getByText(/Salvato «etichette-2026-11-28.pdf» · 3 etichette, caselle 25–27/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Sì, sono stampate' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]?.body).toEqual({ books: ['a', 'b'], rows: [{ label_code: 12, row: 3 }] });
    await waitFor(() => expect(readDevice().nextCell.dorso).toBe(28));
    expect(await screen.findByText('3 etichette tolte dalla coda')).toBeInTheDocument();
    expect(await screen.findByRole('meter')).toBeInTheDocument();
  });

  it('printed_not_yet_changes_nothing', async () => {
    const user = userEvent.setup();
    const calls: { path: string; body: unknown }[] = [];
    show(<Harness items={books(2)} initial={saved} />, calls);
    await user.click(await screen.findByRole('button', { name: 'Non ancora' }));
    expect(await screen.findByRole('meter')).toBeInTheDocument();
    expect(calls).toHaveLength(0);
    expect(readDevice().nextCell.dorso).toBe(1);
    expect(within(document.body).queryByText('Le hai stampate?')).toBeNull();
  });

  it('saved_state_shows_the_file_tile_and_the_check', async () => {
    show(<Harness items={[]} initial={saved} />);
    expect(await screen.findByTestId('file-tile')).toBeInTheDocument();
    const yes = screen.getByRole('button', { name: 'Sì, sono stampate' });
    expect(yes.querySelector('svg')).not.toBeNull();
    expect(screen.getByRole('button', { name: 'Non ancora' }).querySelector('svg')).toBeNull();
  });

  it('saved_text_has_a_singular', async () => {
    show(<Harness items={[]} initial={{ ...saved, count: 1, items: [{ book: 'a' }] }} />);
    expect(await screen.findByText(/Salvato «etichette-2026-11-28.pdf» · 1 etichetta, casella 25\./)).toBeInTheDocument();
  });

  it('bar_sits_in_a_sticky_footer', () => {
    const css = readFileSync(resolve(process.cwd(), 'src/modules/labels/SheetBar.module.css'), 'utf8');
    const foot = /\.foot\s*\{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(foot).toMatch(/position:\s*sticky/);
    expect(foot).toMatch(/bottom:\s*0\b/);
    expect(foot).toMatch(/background:\s*var\(--bk-bg\)/);
  });
});
