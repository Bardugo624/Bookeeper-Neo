import { readFileSync } from 'node:fs';
import { useState } from 'react';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { RawResponse, SheetItem } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import type { AppModule } from '../../app/types';
import { fakeConnection, fakePlatform, type FakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { CalibrateDialog } from './CalibrateDialog';
import { DEFAULT_DEVICE, readDevice, writeDevice } from './labelsDevice';
import { fakeSheets, type FakeSheets } from './testingSheets';
import { PreviewDialog } from './PreviewDialog';
import { SheetBar } from './SheetBar';
import { fakeBatches, fakeBatch, type FakeBatches } from './testingBatches';
import { useBatches } from './useBatches';

const render = vi.hoisted(() => vi.fn());
vi.mock('./pdfPreview', () => ({ renderPdfPage: render }));

const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

const PDF = new Uint8Array([37, 80, 68, 70]);
const items: SheetItem[] = Array.from({ length: 22 }, (_, i) => ({ book: `b${i}` }));

interface Sent {
  mode: string;
  format: string;
  first_cell: number;
  offset_mm: { x: number; y: number };
  outlines: boolean;
  lang: string;
  items: unknown[];
}
let sent: Sent[];
let platform: FakePlatform;
let answer: (body: Sent) => RawResponse;
let server: FakeSheets;
let batches: FakeBatches;

const pdfOk = (): RawResponse => ({ status: 200, bytes: PDF, contentType: 'application/pdf', headers: { 'x-labels-count': '22' } });

function Harness() {
  const [preview, setPreview] = useState(true);
  const [calibrate, setCalibrate] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const [token, setToken] = useState(0);
  const { pending } = useBatches();
  return (
    <>
      <SheetBar items={items} pending={pending} error={error} focusToken={token} onPreview={() => setPreview(true)} />
      {preview ? (
        <PreviewDialog
          items={items}
          onClose={() => setPreview(false)}
          onPending={(r) => {
            setError(r.error ?? null);
            setToken((n) => n + 1);
          }}
          onCalibrate={() => setCalibrate(true)}
        />
      ) : null}
      <CalibrateDialog open={calibrate} onClose={() => setCalibrate(false)} />
    </>
  );
}

function show(start: number = 25, waiting: boolean = false) {
  sent = [];
  batches = fakeBatches(waiting ? [fakeBatch({ id: 'old', count: 3 })] : []);
  server = fakeSheets({ dorso: start });
  const mod: AppModule = { id: 't', routes: [{ path: '/t', element: <Harness /> }] };
  platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) =>
      new URL(r.path, 'http://x').pathname === '/api/v1/me'
        ? ok(ME)
        : (server.handle(r) ?? batches.handle(r) ?? { status: 404, body: { error_code: 'not_found', message: 'x' } }),
  });
  const base = platform.transport.bind(platform);
  platform.transport = (id) => ({
    ...base(id),
    async requestRaw(req) {
      const pdf = batches.raw(req);
      if (pdf) return pdf;
      const body = JSON.parse(new TextDecoder().decode(req.body)) as Sent;
      sent.push(body);
      return answer(body);
    },
  });
  return renderApp({ platform, modules: [mod], route: '/t' });
}

beforeEach(() => {
  render.mockReset();
  render.mockResolvedValue(2);
  answer = pdfOk;
  writeDevice(DEFAULT_DEVICE);
});
afterEach(() => window.localStorage.clear());

describe('PreviewDialog', () => {
  it('preview_requests_the_sheet_with_the_chosen_first_cell', async () => {
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    expect(sent[0]).toMatchObject({ mode: 'preview', format: 'dorso', first_cell: 25, offset_mm: { x: 0, y: 0 }, outlines: false, lang: 'it' });
    expect(sent[0]!.items).toHaveLength(22);
    await waitFor(() => expect(render).toHaveBeenCalled());
    expect(render.mock.calls[0]![1]).toBe(0);
    expect(await screen.findByRole('img', { name: 'Anteprima del foglio 1 di 2' })).toBeInTheDocument();
    expect(screen.getByTestId('meter-words')).toHaveTextContent('22 etichette, dalla casella 25');
    expect(screen.getByRole('button', { name: 'Casella 25: si comincia da qui' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Casella 3: già usata' })).toBeInTheDocument();
  });

  it('clicking_a_cell_moves_the_first_cell', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('button', { name: 'Casella 31' }));
    expect(screen.getByTestId('first-cell')).toHaveTextContent('31');
    expect(screen.getByRole('button', { name: 'Casella 31: si comincia da qui' })).toBeInTheDocument();
    // The PDF is asked again after the pause.
    await waitFor(() => expect(sent).toHaveLength(2), { timeout: 2000 });
    expect(sent[1]!.first_cell).toBe(31);
    await user.click(screen.getByRole('button', { name: 'Una casella in meno' }));
    expect(screen.getByTestId('first-cell')).toHaveTextContent('30');
  });

  it('outlines_toggle_is_sent', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('checkbox', { name: /Disegna i bordi delle caselle/ }));
    await waitFor(() => expect(sent).toHaveLength(2), { timeout: 2000 });
    expect(sent[1]!.outlines).toBe(true);
  });

  it('create_pdf_makes_the_batch_saves_it_and_asks_if_printed', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('button', { name: 'Crea il PDF' }));
    await waitFor(() => expect(platform.saved).toHaveLength(1));
    expect(batches.created).toHaveLength(1);
    expect(batches.created[0]).toMatchObject({ format: 'dorso', first_cell: 25, outlines: false, lang: 'it' });
    expect((batches.created[0] as { items: unknown[] }).items).toHaveLength(22);
    expect(batches.pdfs).toEqual([{ id: 'new1', x: '0', y: '0' }]);
    expect(platform.saved[0]!.suggestedName).toMatch(/^etichette-\d{4}-\d{2}-\d{2}\.pdf$/);
    expect(platform.saved[0]!.filters).toEqual([{ name: 'PDF', extensions: ['pdf'] }]);
    expect(Array.from(platform.saved[0]!.bytes)).toEqual(Array.from(PDF));
    expect(await screen.findByText('Le hai stampate?')).toBeInTheDocument();
    expect(screen.getAllByText(/22 etichette, PDF di Anna, il \d+ novembre alle/).length).toBeGreaterThan(0);
    expect(screen.getByText(/25–46 sul foglio iniziato|22 etichette, dalla casella 25/)).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('cancelling_the_save_discards_the_batch', async () => {
    const user = userEvent.setup();
    show();
    platform.setSaveResult({ saved: false });
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('button', { name: 'Crea il PDF' }));
    await waitFor(() => expect(batches.discards).toEqual(['new1']));
    await waitFor(() => expect(screen.getByRole('button', { name: 'Crea il PDF' })).toBeEnabled());
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    expect(screen.queryByText('Le hai stampate?')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Riprova' })).not.toBeInTheDocument();
    // The batch made for the file is thrown away: nothing waits for an answer.
    expect(batches.discards).toEqual(['new1']);
    expect(batches.batches).toEqual([]);
  });

  it('a_failed_save_leaves_the_question', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    batches.failNext.pdf = { status: 500, code: 'internal' };
    await user.click(screen.getByRole('button', { name: 'Crea il PDF' }));
    // The batch exists and waits: the preview closes and the question carries the error.
    expect(await screen.findByText('Le hai stampate?')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByText(/Il PDF è pronto, ma non è stato salvato/)).toBeInTheDocument();
    expect(platform.saved).toHaveLength(0);
    expect(batches.discards).toEqual([]);
    expect(batches.batches).toHaveLength(1);
    expect(screen.getByRole('button', { name: 'Apri il PDF' })).toBeInTheDocument();
  });

  it('a_batch_already_waiting_closes_the_preview_on_the_question', async () => {
    const user = userEvent.setup();
    show(25, true);
    await waitFor(() => expect(sent).toHaveLength(1));
    // The question is already on the page (the bar behind), the preview was open over it.
    await user.click(screen.getByRole('button', { name: 'Crea il PDF' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(batches.batches).toHaveLength(1);
    expect(platform.saved).toHaveLength(0);
    expect(await screen.findByText('Le hai stampate?')).toBeInTheDocument();
  });

  it('shows_the_error_with_retry', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    batches.failNext.create = { status: 500, code: 'internal' };
    await user.click(screen.getByRole('button', { name: 'Crea il PDF' }));
    const retry = await screen.findByRole('button', { name: 'Riprova' });
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    await user.click(retry);
    await waitFor(() => expect(platform.saved).toHaveLength(1));
  });
});

describe('PreviewDialog and the shared sheet', () => {
  it('cancel_keeps_the_chosen_cell', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('button', { name: 'Casella 31' }));
    // Saved at once, before any «Crea il PDF».
    await waitFor(() => expect(server.puts).toEqual([{ format: 'dorso', next_cell: 31, only_if_unset: false }]));
    await user.click(screen.getByRole('button', { name: 'Annulla' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(server.sheets.find((x) => x.format === 'dorso')?.next_cell).toBe(31);
    // The bar behind says it, too: 31 cells used are 30 + this print.
    expect(await screen.findByText('22 etichette, dalla casella 31')).toBeInTheDocument();
    expect(server.puts).toHaveLength(1);
  });
});

describe('PreviewDialog sheet', () => {
  it('start_tag_stays_on_the_sheet_in_the_first_row_and_column', async () => {
    show(1);
    const cell = await screen.findByRole('button', { name: 'Casella 1: si comincia da qui' });
    const tag = cell.querySelector('[data-h]')!;
    // Above the cell: below it the tag would cover the label of the second row.
    expect(tag).toHaveAttribute('data-v', 'above');
    expect(tag).toHaveAttribute('data-h', 'left');
    const css = readFileSync('src/modules/labels/SheetGrid.module.css', 'utf8');
    expect(css).toMatch(/\.tag\[data-h='left'\]\s*{[^}]*left: 0/);
    expect(css).toMatch(/\.tag\s*{[^}]*bottom: calc\(100% \+ 4px\)/);
  });

  it('start_tag_in_the_left_half_anchors_left', async () => {
    // Cell 2 of the spine sheet is in the second column, still in the left half of A4.
    show(2);
    const cell = await screen.findByRole('button', { name: 'Casella 2: si comincia da qui' });
    const tag = cell.querySelector('[data-h]')!;
    expect(tag).toHaveAttribute('data-h', 'left');
    expect(tag).toHaveAttribute('data-v', 'above');
  });

  it('a_failed_fetch_keeps_retry_after_an_old_draw', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(render).toHaveBeenCalled());
    answer = (b) => (b.mode === 'preview' ? { status: 500, bytes: new TextEncoder().encode('{"error_code":"internal","message":"boom"}'), contentType: 'application/json', headers: {} } : pdfOk());
    await user.click(screen.getByRole('button', { name: 'Casella 31' }));
    expect(await screen.findByRole('button', { name: 'Riprova' }, { timeout: 2000 })).toBeInTheDocument();
    // The old PDF is drawn again (the page changes), the error stays.
    render.mockClear();
    await user.click(screen.getByRole('button', { name: 'Foglio successivo' }));
    await waitFor(() => expect(render).toHaveBeenCalled());
    expect(screen.getByRole('button', { name: 'Riprova' })).toBeInTheDocument();
    answer = pdfOk;
    await user.click(screen.getByRole('button', { name: 'Riprova' }));
    await waitFor(() => expect(screen.queryByRole('button', { name: 'Riprova' })).not.toBeInTheDocument());
  });

  it('sheet_is_sized_by_height_and_white', () => {
    const css = readFileSync('src/modules/labels/PreviewDialog.module.css', 'utf8');
    const grid = readFileSync('src/modules/labels/SheetGrid.module.css', 'utf8');
    const used = new RegExp('\\.used\\s*{([^}]*)}').exec(grid)![1]!;
    const rule = (name: string) => new RegExp(`\\.${name}\\s*{([^}]*)}`).exec(css)![1]!;
    // The paper's own colours are set once, on every drawn sheet, and used by the cells: white also in the dark theme.
    const paper = new RegExp('\\.paper\\s*{([^}]*)}').exec(grid)![1]!;
    expect(paper).toMatch(/--sheet-hatch: rgb\(0 0 0 \/ 0\.12\)/);
    expect(paper).toMatch(/--sheet-used-line: #b9b2a6/);
    expect(paper).toMatch(/background: #ffffff/);
    // The theme's ramps turn over in the dark: the paper cannot borrow them.
    expect(paper).not.toMatch(/var\(/);
    expect(rule('sheet')).toMatch(/composes: paper/);
    expect(readFileSync('src/modules/labels/SheetPopover.module.css', 'utf8')).toMatch(/\.paper {\s*composes: paper/);
    expect(rule('sheet')).toMatch(/aspect-ratio: 210 \/ 297/);
    expect(rule('sheet')).toMatch(/height: /);
    expect(rule('sheet')).not.toMatch(/\n\s*width:/);
    expect(used).not.toMatch(/--bk-surface/);
    expect(used).toMatch(/--sheet-hatch/);
    expect(used).toMatch(/--sheet-used-line/);
  });
});

describe('PreviewDialog later sheets', () => {
  it('later_sheets_do_not_talk_about_the_first_cell', async () => {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(render).toHaveBeenCalled());
    expect(screen.getByRole('group', { name: 'Caselle del foglio' })).toBeInTheDocument();
    expect(screen.getByTestId('first-cell')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Foglio successivo' }));
    expect(screen.queryByTestId('first-cell')).not.toBeInTheDocument();
    expect(screen.queryByText(/Tocca sul foglio la prima casella/)).not.toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'Caselle del foglio' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Casella \d+/ })).not.toBeInTheDocument();
    expect(screen.getAllByText('Foglio 2 di 2')).toHaveLength(1);
  });
});

describe('CalibrateDialog', () => {
  async function openCalibration() {
    const user = userEvent.setup();
    show();
    await waitFor(() => expect(sent).toHaveLength(1));
    await user.click(screen.getByRole('button', { name: 'calibra la stampante' }));
    const dialog = await screen.findByRole('dialog', { name: 'Calibra la stampante' });
    return { user, dialog };
  }

  it('calibration_saves_the_offset_and_the_test_page_uses_it', async () => {
    const { user } = await openCalibration();
    await user.click(screen.getByRole('button', { name: 'In orizzontale: un po\' meno' }));
    await user.click(screen.getByRole('button', { name: 'In orizzontale: un po\' meno' }));
    await user.click(screen.getByRole('button', { name: 'In verticale: un po\' di più' }));
    expect(screen.getByTestId('offset-horizontal')).toHaveTextContent('-1,0 mm');
    expect(screen.getByTestId('offset-vertical')).toHaveTextContent('+0,5 mm');

    await user.click(screen.getByRole('button', { name: 'Crea la pagina di prova' }));
    await waitFor(() => expect(sent.some((s) => s.mode === 'test')).toBe(true));
    expect(sent.find((s) => s.mode === 'test')).toMatchObject({ format: 'dorso', offset_mm: { x: -1, y: 0.5 } });
    await waitFor(() => expect(platform.saved).toHaveLength(1));
    expect(platform.saved[0]!.suggestedName).toMatch(/^pagina-di-prova-\d{4}-\d{2}-\d{2}\.pdf$/);

    await user.click(screen.getByRole('button', { name: 'Salva' }));
    expect(readDevice().offset).toEqual({ x: -1, y: 0.5 });
    // The preview asks for the sheet again with the shift.
    await waitFor(() => expect(sent.some((s) => s.mode === 'preview' && s.offset_mm.x === -1)).toBe(true), { timeout: 2000 });
  });

  it('stepper_clamps_between_minus_five_and_five', async () => {
    const { user } = await openCalibration();
    const plus = screen.getByRole('button', { name: 'In orizzontale: un po\' di più' });
    for (let i = 0; i < 14; i++) if (!(plus as HTMLButtonElement).disabled) await user.click(plus);
    expect(screen.getByTestId('offset-horizontal')).toHaveTextContent('+5,0 mm');
    expect(plus).toBeDisabled();
    const minus = screen.getByRole('button', { name: 'In verticale: un po\' meno' });
    for (let i = 0; i < 22; i++) if (!(minus as HTMLButtonElement).disabled) await user.click(minus);
    expect(screen.getByTestId('offset-vertical')).toHaveTextContent('-5,0 mm');
    await user.click(screen.getByRole('button', { name: 'Azzera' }));
    expect(screen.getByTestId('offset-vertical')).toHaveTextContent('0,0 mm');
  });
});
