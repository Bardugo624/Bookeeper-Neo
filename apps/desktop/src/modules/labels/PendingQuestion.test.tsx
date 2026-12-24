import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useQueryClient } from '@tanstack/react-query';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { LabelBook, LabelQueue } from '@bookeeper/api';
import { renderApp } from '../../app/testing';
import { fakeConnection, fakePlatform } from '../../platform/testing';
import { ME, ok } from '../../session/fixtures';
import { DEFAULT_DEVICE, writeDevice } from './labelsDevice';
import { module } from './routes';
import { fakeBatch, fakeBatches, type FakeBatches } from './testingBatches';
import { fakeSheets, type FakeSheets } from './testingSheets';
import { LATER_KEY } from './useBatches';

const hoisted = vi.hoisted(() => ({ onSave: null as null | (() => void) }));

// The preview needs a PDF; this stand-in «saves»: a batch is made and waits.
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

const proto = window.HTMLElement.prototype as unknown as Record<string, unknown>;
proto.hasPointerCapture ??= () => false;
proto.setPointerCapture ??= () => undefined;
proto.releasePointerCapture ??= () => undefined;
proto.scrollIntoView ??= () => undefined;

const NOW = Math.floor(Date.now() / 1000);

const book = (id: string, slot: number): LabelBook => ({
  book_id: id,
  title: `Libro ${id}`,
  authors: [],
  progressive_number: null,
  location: { shelf_id: 's1', shelf_name: 'Mobile 1', room_name: null, label_code: 1, row: 1, slot },
  printed: null,
  reason: 'new',
});

const queue = (): LabelQueue => ({ books: [book('a', 1), book('b', 2), book('c', 3)], rows: [], last_printed_at: NOW });
const emptyQueue = (): LabelQueue => ({ books: [], rows: [], last_printed_at: NOW });

interface World {
  queue: LabelQueue;
  batches: FakeBatches;
  sheets: FakeSheets;
  printed: number;
}

function show(start: { queue?: LabelQueue; batches?: ReturnType<typeof fakeBatch>[]; sheet?: number } = {}) {
  const world: World = {
    queue: start.queue ?? queue(),
    batches: fakeBatches(start.batches ?? []),
    sheets: fakeSheets(start.sheet === undefined ? {} : { dorso: start.sheet }),
    printed: 0,
  };
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const p = new URL(r.path, 'http://x').pathname;
      if (p === '/api/v1/me') return ok(ME);
      const answer = world.sheets.handle(r) ?? world.batches.handle(r);
      if (answer) return answer;
      if (p === '/api/v1/labels/queue') return ok(world.queue);
      if (p === '/api/v1/labels/printed') {
        world.printed += 1;
        return { status: 204, body: null };
      }
      if (p === '/api/v1/labels/count') return ok({ books: world.queue.books.length, rows: 0, total: world.queue.books.length });
      if (p === '/api/v1/shelves') return ok({ items: [], total: 0 });
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  const base = platform.transport.bind(platform);
  platform.transport = (id) => ({
    ...base(id),
    async requestRaw(req) {
      return world.batches.raw(req) ?? { status: 404, bytes: new Uint8Array(), contentType: 'text/plain', headers: {} };
    },
  });
  const view = renderApp({ platform, modules: [module], route: '/labels' });
  return { ...view, platform, world };
}

beforeEach(() => {
  writeDevice(DEFAULT_DEVICE);
  hoisted.onSave = null;
});
afterEach(() => window.localStorage.clear());

const question = () => screen.findByRole('group', { name: 'Le hai stampate?' });

describe('the question', () => {
  it('the_question_is_still_there_after_leaving_the_page', async () => {
    const first = show({ batches: [fakeBatch()] });
    const group = await question();
    // Who, when and where the labels fall.
    expect(within(group).getByText(/20 etichette, PDF di Paola, il \d+ novembre alle \d+:\d+/)).toBeInTheDocument();
    expect(within(group).getByText(/50–65 sul foglio iniziato, 1–4 su un foglio nuovo/)).toBeInTheDocument();
    // Opening the page with a waiting batch does not steal the focus.
    expect(group).not.toHaveFocus();
    first.unmount();
    // The batch is on the server: a new session, even another computer, finds it.
    window.localStorage.clear();
    show({ batches: first.world.batches.batches });
    expect(await question()).toBeInTheDocument();
  });

  it('today_and_yesterday_are_said_in_words', async () => {
    show({ batches: [fakeBatch({ created_at: NOW - 5 })] });
    expect(await screen.findByText(/PDF di Paola, oggi alle \d+:\d+/)).toBeInTheDocument();
  });

  it('not_yet_keeps_only_the_line', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Non ancora' }));
    expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull();
    const line = await screen.findByTestId('pending-line');
    expect(line).toHaveTextContent('Un PDF aspetta una risposta · 20 etichette · Rispondi');
    expect(await screen.findByRole('meter')).toBeInTheDocument();
    expect(window.localStorage.getItem(LATER_KEY)).toBe('b1');
    // Nothing was written anywhere.
    expect(view.world.batches.answers).toEqual([]);
    expect(view.world.batches.discards).toEqual([]);
    expect(view.world.sheets.puts).toEqual([]);
    // Leaving and coming back on this computer: still only the line. Another computer: the question.
    view.unmount();
    const again = show({ batches: view.world.batches.batches });
    expect(await screen.findByTestId('pending-line')).toBeInTheDocument();
    again.unmount();
    window.localStorage.clear();
    show({ batches: view.world.batches.batches });
    expect(await question()).toBeInTheDocument();
  });

  it('replying_from_the_line_brings_the_question_back', async () => {
    const user = userEvent.setup();
    window.localStorage.setItem(LATER_KEY, 'b1');
    show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Rispondi' }));
    const group = await question();
    await waitFor(() => expect(group).toHaveFocus());
    expect(window.localStorage.getItem(LATER_KEY)).toBeNull();
  });

  it('preview_asks_first_when_a_pdf_waits', async () => {
    const user = userEvent.setup();
    window.localStorage.setItem(LATER_KEY, 'b1');
    show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: /^Anteprima/ }));
    // The same labels would come out twice: the question comes first, and the preview does not open.
    expect(await question()).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Salva finto' })).toBeNull();
  });

  it('yes_empties_the_queue_and_moves_the_sheet', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()], sheet: 50 });
    view.world.batches.onAnswer = () => {
      view.world.queue = emptyQueue();
      view.world.sheets.sheets.find((s) => s.format === 'dorso')!.next_cell = 5;
    };
    await user.click(await screen.findByRole('button', { name: 'Sì, tutte' }));
    expect(await screen.findByText('20 etichette stampate')).toBeInTheDocument();
    expect(view.world.batches.answers).toEqual([{ id: 'b1', body: { redo: [], not_out: [] } }]);
    // The queue is empty and the sheet moved: the page says where the next print starts.
    expect(await screen.findByText('Tutte le etichette sono a posto')).toBeInTheDocument();
    expect(await screen.findByText(/la prossima stampa parte dalla 5\./)).toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull();
    // The queue is empty: the focus goes to the title.
    await waitFor(() => expect(screen.getByRole('heading', { level: 1, name: 'Etichette' })).toHaveFocus());
    // «Sì» does not touch the old, unversioned address.
    expect(view.world.printed).toBe(0);
  });

  it('undo_brings_the_question_back', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Sì, tutte' }));
    await user.click(await screen.findByRole('button', { name: 'Annulla' }));
    await waitFor(() => expect(view.world.batches.undos).toEqual(['b1']));
    expect(await question()).toBeInTheDocument();
    // The question says it by itself: a message would cover its answers.
    await waitFor(() => expect(screen.getByRole('group', { name: 'Le hai stampate?' })).toHaveFocus());
    expect(screen.queryByText('Annullato: la domanda è tornata.')).toBeNull();
  });

  it('not_yet_moves_the_focus_to_reply', async () => {
    const user = userEvent.setup();
    show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Non ancora' }));
    expect(screen.getByRole('button', { name: 'Rispondi' })).toHaveFocus();
  });

  it('thrown_away_elsewhere_moves_on', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await question();
    view.world.batches.batches = [];
    await user.click(screen.getByRole('button', { name: 'Sì, tutte' }));
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull());
    await waitFor(() => expect(document.body).not.toHaveFocus());
  });

  it('undo_too_late_says_so', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Sì, tutte' }));
    view.world.batches.failNext.undo = { status: 409, code: 'labels_not_last' };
    await user.click(await screen.findByRole('button', { name: 'Annulla' }));
    expect(await screen.findByText('Troppo tardi per annullare: nel frattempo è cambiato qualcosa.')).toBeInTheDocument();
    expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull();
  });

  it('someone_else_answered', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await question();
    // The other computer answers while this one still shows the question.
    view.world.batches.batches = [fakeBatch({ status: 'answered', answered_by: 'Paola' })];
    await user.click(screen.getByRole('button', { name: 'Sì, tutte' }));
    expect(await screen.findByText('Ha già risposto Paola')).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull());
  });

  it('someone_else_answered_without_a_name', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    await question();
    view.world.batches.batches = [fakeBatch({ status: 'answered', answered_by: null })];
    await user.click(screen.getByRole('button', { name: 'Sì, tutte' }));
    expect(await screen.findByText('Qualcuno ha già risposto')).toBeInTheDocument();
  });

  it('throwing_it_away_changes_nothing_else', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()], sheet: 50 });
    await question();
    await user.click(screen.getByRole('button', { name: 'Altre azioni' }));
    await user.click(await screen.findByRole('menuitem', { name: 'Non le stampo più' }));
    await waitFor(() => expect(view.world.batches.discards).toEqual(['b1']));
    await waitFor(() => expect(screen.queryByRole('group', { name: 'Le hai stampate?' })).toBeNull());
    // The queue and the sheet stay as they are.
    expect(view.world.batches.answers).toEqual([]);
    expect(view.world.printed).toBe(0);
    expect(view.world.sheets.puts).toEqual([]);
    expect(view.world.sheets.sheets.find((s) => s.format === 'dorso')?.next_cell).toBe(50);
    expect(screen.getByRole('checkbox', { name: 'Seleziona Libro a' })).toBeChecked();
    expect(await screen.findByRole('meter')).toBeInTheDocument();
  });

  it('the_pdf_opens_with_this_computers_offset', async () => {
    const user = userEvent.setup();
    writeDevice({ ...DEFAULT_DEVICE, offset: { x: 1.5, y: -0.5 } });
    const view = show({ batches: [fakeBatch()] });
    await user.click(await screen.findByRole('button', { name: 'Apri il PDF' }));
    await waitFor(() => expect(view.platform.openedFiles).toHaveLength(1));
    expect(view.world.batches.pdfs).toEqual([{ id: 'b1', x: '1.5', y: '-0.5' }]);
    const opened = view.platform.openedFiles[0]!;
    expect(opened.mime).toBe('application/pdf');
    expect(opened.name).toMatch(/^etichette-\d{4}-\d{2}-\d{2}\.pdf$/);
    expect(Array.from(opened.bytes)).toEqual([37, 80, 68, 70]);
    // Opening is not answering.
    expect(view.world.batches.answers).toEqual([]);
  });

  it('the_question_shows_with_an_empty_queue', async () => {
    show({ queue: emptyQueue(), batches: [fakeBatch()] });
    expect(await question()).toBeInTheDocument();
    expect(screen.getByText('Tutte le etichette sono a posto')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Sì, tutte' })).toBeInTheDocument();
  });

  it('focus_goes_to_the_question_after_saving', async () => {
    const user = userEvent.setup();
    const view = show();
    hoisted.onSave = () => {
      view.world.batches.batches = [fakeBatch()];
    };
    await user.click(await screen.findByRole('button', { name: /^Anteprima/ }));
    await user.click(await screen.findByRole('button', { name: 'Salva finto' }));
    const group = await question();
    await waitFor(() => expect(group).toHaveFocus());
    // Announced: the question is read out in a status region.
    await waitFor(() => expect(within(group).getByRole('status')).toHaveTextContent(/Le hai stampate\? 20 etichette, PDF di Paola/));
  });

  it('after_the_answer_the_focus_goes_to_the_list', async () => {
    const user = userEvent.setup();
    const view = show({ batches: [fakeBatch()] });
    view.world.batches.onAnswer = () => undefined;
    await user.click(await screen.findByRole('button', { name: 'Sì, tutte' }));
    await act(async () => {
      await new Promise((r) => setTimeout(r, 20));
    });
    const list = screen.getByRole('list', { name: 'Senza etichetta' }).closest('[tabindex="-1"]');
    expect(list).toHaveFocus();
  });

  it('the_narrow_bar_puts_the_text_above_and_the_answers_below', () => {
    const css = readFileSync(resolve(process.cwd(), 'src/modules/labels/PendingQuestion.module.css'), 'utf8');
    const narrow = /@container sheetbar \(max-width: \d+px\)\s*\{([\s\S]*?)\n\}/.exec(css)?.[1] ?? '';
    expect(narrow).toMatch(/\.question\s*\{[^}]*flex-wrap:\s*wrap/);
    expect(narrow).toMatch(/\.answers\s*\{[^}]*flex-basis:\s*100%/);
    expect(css).not.toMatch(/@media[^{]*max-width/);
  });
});
