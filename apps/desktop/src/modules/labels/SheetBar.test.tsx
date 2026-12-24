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
import { DEVICE_KEY, readDevice } from './labelsDevice';
import { SheetBar, type SavedSheet } from './SheetBar';
import { fakeSheets, type FakeSheets } from './testingSheets';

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

function show(ui: React.ReactElement, calls: { path: string; body: unknown }[] = [], server: FakeSheets = fakeSheets()) {
  const mod: AppModule = { id: 't', routes: [{ path: '/t', element: ui }] };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const p = new URL(r.path, 'http://x').pathname;
      if (p === '/api/v1/me') return ok(ME);
      const sheets = server.handle(r);
      if (sheets) return sheets;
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
    const view = show(<Harness items={books(22)} />, [], fakeSheets({ dorso: 25 }));
    const meter = await screen.findByRole('meter');
    await waitFor(() => expect(meter).toHaveAttribute('aria-valuetext', '46 di 65 caselle'));
    expect(screen.getByText('22 etichette, dalla casella 25')).toBeInTheDocument();
    expect(screen.getByText('Ne mancano 19 per finire il foglio')).toBeInTheDocument();
    view.unmount();
    show(<Harness items={books(10)} />, [], fakeSheets({ dorso: 25 }));
    await waitFor(async () => expect((await screen.findByRole('meter')).getAttribute('aria-valuetext')).toBe('34 di 65 caselle'));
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

  it('the_sheet_can_be_changed_from_the_bar', async () => {
    const user = userEvent.setup();
    const server = fakeSheets({ dorso: 25 }, 'Paola');
    show(<Harness items={books(20)} />, [], server);
    expect(await screen.findByText('44 di 65 caselle')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cambia foglio' }));
    const pop = await screen.findByTestId('sheet-popover');
    expect(within(pop).getByText(/Vale per tutti i computer della libreria\. Ultima modifica: Paola, /)).toBeInTheDocument();
    expect(within(pop).getByTestId('sheet-cell')).toHaveTextContent('25');
    await user.click(within(pop).getByRole('button', { name: 'Casella 31' }));
    await waitFor(() => expect(server.puts).toEqual([{ format: 'dorso', next_cell: 31, only_if_unset: false }]));
    expect(within(pop).getByTestId('sheet-cell')).toHaveTextContent('31');
    await user.click(within(pop).getByRole('button', { name: 'Una casella in più' }));
    await waitFor(() => expect(server.puts.at(-1)?.next_cell).toBe(32));
    expect(screen.getByText('20 etichette, dalla casella 32')).toBeInTheDocument();
    expect(screen.getByText('51 di 65 caselle')).toBeInTheDocument();
  });

  it('nobody_has_chosen_so_there_is_no_last_change', async () => {
    const user = userEvent.setup();
    show(<Harness items={books(2)} />);
    await user.click(await screen.findByRole('button', { name: 'Cambia foglio' }));
    const pop = await screen.findByTestId('sheet-popover');
    expect(within(pop).getByText('Vale per tutti i computer della libreria.')).toBeInTheDocument();
    expect(within(pop).queryByText(/Ultima modifica/)).toBeNull();
  });

  it('a_new_sheet_starts_at_one', async () => {
    const user = userEvent.setup();
    const server = fakeSheets({ dorso: 25 });
    show(<Harness items={books(3)} />, [], server);
    await user.click(await screen.findByRole('button', { name: 'Cambia foglio' }));
    await user.click(await screen.findByRole('button', { name: 'Ho un foglio nuovo' }));
    await waitFor(() => expect(server.puts).toEqual([{ format: 'dorso', next_cell: 1, only_if_unset: false }]));
    expect(await screen.findByText('3 etichette, dalla casella 1')).toBeInTheDocument();
  });

  it('the_narrow_bar_is_decided_by_the_bar_and_the_meter_moves_only_with_motion', () => {
    const css = readFileSync(resolve(process.cwd(), 'src/modules/labels/SheetBar.module.css'), 'utf8');
    expect(css).toMatch(/\.bar\s*\{[^}]*container:\s*sheetbar \/ inline-size/);
    expect(css).toMatch(/@container sheetbar \(max-width: \d+px\)/);
    expect(css).not.toMatch(/@media[^{]*max-width/);
    const motion = /@media \(prefers-reduced-motion: no-preference\)\s*\{([\s\S]*?)\n\}/.exec(css)?.[1] ?? '';
    expect(motion).toMatch(/transition:\s*width/);
    expect(css.replace(motion, '')).not.toMatch(/transition:/);
  });

  const saved: SavedSheet = { fileName: 'etichette-2026-11-28.pdf', count: 3, firstCell: 25, items: [{ book: 'a' }, { book: 'b' }, { row: { label_code: 12, row: 3 } }] };

  it('printed_yes_records_and_advances', async () => {
    const user = userEvent.setup();
    const calls: { path: string; body: unknown }[] = [];
    const server = fakeSheets({ dorso: 25 });
    show(<Harness items={[]} initial={saved} />, calls, server);
    expect(await screen.findByText('Le hai stampate?')).toBeInTheDocument();
    expect(screen.getByText(/Salvato «etichette-2026-11-28.pdf» · 3 etichette, caselle 25–27/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Sì, sono stampate' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]?.body).toEqual({ books: ['a', 'b'], rows: [{ label_code: 12, row: 3 }] });
    await waitFor(() => expect(server.puts).toEqual([{ format: 'dorso', next_cell: 28, only_if_unset: false }]));
    expect(await screen.findByText('3 etichette tolte dalla coda')).toBeInTheDocument();
    expect(await screen.findByRole('meter')).toBeInTheDocument();
  });

  it('printed_not_yet_changes_nothing', async () => {
    const user = userEvent.setup();
    const calls: { path: string; body: unknown }[] = [];
    const server = fakeSheets();
    show(<Harness items={books(2)} initial={saved} />, calls, server);
    await user.click(await screen.findByRole('button', { name: 'Non ancora' }));
    expect(await screen.findByRole('meter')).toBeInTheDocument();
    expect(calls).toHaveLength(0);
    expect(server.puts).toHaveLength(0);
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
