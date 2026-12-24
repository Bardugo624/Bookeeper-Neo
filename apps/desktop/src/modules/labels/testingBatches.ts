import type { LabelBatch, LabelBatchItem, RawRequest, RawResponse } from '@bookeeper/api';
import { ok } from '../../session/fixtures';
import { FORMATS } from './sheetMath';

const NOW = 1_700_000_000;
const PDF = new Uint8Array([37, 80, 68, 70]);

/** A batch of dorso labels, waiting for its answer unless `over` says otherwise. */
export function fakeBatch(over: Partial<LabelBatch> = {}): LabelBatch {
  const count = over.count ?? 20;
  const first = over.first_cell ?? 50;
  const per = FORMATS.dorso.perSheet;
  const used = first - 1 + count;
  return {
    id: 'b1',
    created_at: NOW,
    created_by: 'Paola',
    format: 'dorso',
    first_cell: first,
    outlines: false,
    lang: 'it',
    count,
    books: count,
    rows: 0,
    shelves: 0,
    sheets: Math.max(1, Math.ceil(used / per)),
    last_cell: used > per ? used - per * (Math.ceil(used / per) - 1) : used,
    status: 'pending',
    answered_at: null,
    answered_by: null,
    good: 0,
    redo: 0,
    not_out: 0,
    can_undo: false,
    shelf_name: null,
    ...over,
  };
}

/** The `count` books of a batch, in print order, on the pages and cells they fall on. */
export function fakeItems(batch: LabelBatch): LabelBatchItem[] {
  const per = FORMATS.dorso.perSheet;
  return Array.from({ length: batch.count }, (_, pos) => {
    const at = batch.first_cell - 1 + pos;
    return {
      pos,
      page: Math.floor(at / per),
      cell: (at % per) + 1,
      kind: 'book' as const,
      book_id: `k${pos}`,
      title: `Libro ${pos}`,
      progressive: 100 + pos,
      label_code: 4,
      shelf_row: 1,
      shelf_name: 'Libreria',
      outcome: null,
    };
  });
}

/** What the server would record: a sheet that did not come out wins over a label to redo. */
function tally(batch: LabelBatch, items: LabelBatchItem[], body: { redo: number[]; not_out: number[] }) {
  const notOut = items.filter((i) => body.not_out.includes(i.page)).length;
  const redo = items.filter((i) => body.redo.includes(i.pos) && !body.not_out.includes(i.page)).length;
  return { good: batch.count - redo - notOut, redo, not_out: notOut };
}

type Reply = { status: number; body: unknown };
const fail = (status: number, code: string): Reply => ({ status, body: { error_code: code, message: 'x' } });

/** A fake server for `/labels/batches`, for the tests of this module. */
export interface FakeBatches {
  batches: LabelBatch[];
  /** The items of each batch (`fakeItems` when not set). */
  items: Record<string, LabelBatchItem[]>;
  created: unknown[];
  answers: { id: string; body: { redo: number[]; not_out: number[] } }[];
  undos: string[];
  discards: string[];
  /** Every PDF asked, with its shift. */
  pdfs: { id: string; x: string | null; y: string | null }[];
  /** Makes the next call of that kind answer with this status and code. */
  failNext: Partial<Record<'create' | 'answer' | 'undo' | 'discard' | 'pdf', { status: number; code: string }>>;
  /** Runs when a batch is answered, to let a test change the queue. */
  onAnswer?: (batch: LabelBatch, body: { redo: number[]; not_out: number[] }) => void;
  onUndo?: (batch: LabelBatch) => void;
  /** Answers a JSON request about the batches; `undefined` when it is about something else. */
  handle(req: { method: string; path: string; body?: unknown }): Reply | undefined;
  /** Answers the request of a PDF; `undefined` when it is not one. */
  raw(req: RawRequest): RawResponse | undefined;
}

export function fakeBatches(start: LabelBatch[] = []): FakeBatches {
  const fake: FakeBatches = {
    batches: start,
    items: {},
    created: [],
    answers: [],
    undos: [],
    discards: [],
    pdfs: [],
    failNext: {},
    handle(req) {
      const url = new URL(req.path, 'http://x');
      const path = url.pathname;
      const take = (kind: keyof FakeBatches['failNext']) => {
        const f = fake.failNext[kind];
        delete fake.failNext[kind];
        return f ? fail(f.status, f.code) : undefined;
      };
      if (path === '/api/v1/labels/batches' && req.method === 'GET') return ok({ batches: fake.batches });
      if (path === '/api/v1/labels/batches' && req.method === 'POST') {
        fake.created.push(req.body);
        const failed = take('create');
        if (failed) return failed;
        if (fake.batches.some((b) => b.status === 'pending')) return fail(409, 'labels_pending');
        const body = req.body as { items: unknown[]; first_cell: number };
        const batch = fakeBatch({ id: `new${fake.created.length}`, count: body.items.length, first_cell: body.first_cell, created_by: 'Anna' });
        fake.batches = [batch, ...fake.batches];
        return { status: 201, body: { batch, skipped: 0 } };
      }
      const m = /^\/api\/v1\/labels\/batches\/([^/]+)(?:\/(items|answer|undo))?$/.exec(path);
      if (!m) return undefined;
      const id = decodeURIComponent(m[1]!);
      const batch = fake.batches.find((b) => b.id === id);
      if (!batch) return fail(404, 'not_found');
      const set = (next: LabelBatch) => (fake.batches = fake.batches.map((b) => (b.id === id ? next : b)));
      if (m[2] === 'items' && req.method === 'GET') return ok({ items: fake.items[id] ?? fakeItems(batch) });
      if (m[2] === 'answer' && req.method === 'POST') {
        const body = req.body as { redo: number[]; not_out: number[] };
        fake.answers.push({ id, body });
        const failed = take('answer');
        if (failed) return failed;
        if (batch.status === 'answered') return fail(409, 'labels_answered');
        const next = { ...batch, status: 'answered' as const, answered_by: 'Anna', answered_at: NOW + 60, can_undo: true, ...tally(batch, fake.items[id] ?? fakeItems(batch), body) };
        set(next);
        fake.onAnswer?.(next, body);
        return ok(next);
      }
      if (m[2] === 'undo' && req.method === 'POST') {
        fake.undos.push(id);
        const failed = take('undo');
        if (failed) return failed;
        const next = { ...batch, status: 'pending' as const, answered_by: null, answered_at: null, can_undo: false, good: 0, redo: 0, not_out: 0 };
        set(next);
        fake.onUndo?.(next);
        return ok(next);
      }
      if (!m[2] && req.method === 'DELETE') {
        fake.discards.push(id);
        const failed = take('discard');
        if (failed) return failed;
        if (batch.status === 'answered') return fail(409, 'labels_answered');
        fake.batches = fake.batches.filter((b) => b.id !== id);
        return { status: 204, body: null };
      }
      return undefined;
    },
    raw(req) {
      const url = new URL(req.path, 'http://x');
      const m = /^\/api\/v1\/labels\/batches\/([^/]+)\/pdf$/.exec(url.pathname);
      if (!m || req.method !== 'GET') return undefined;
      fake.pdfs.push({ id: decodeURIComponent(m[1]!), x: url.searchParams.get('x'), y: url.searchParams.get('y') });
      const f = fake.failNext.pdf;
      delete fake.failNext.pdf;
      if (f) return { status: f.status, bytes: new TextEncoder().encode(JSON.stringify({ error_code: f.code, message: 'x' })), contentType: 'application/json', headers: {} };
      return { status: 200, bytes: PDF, contentType: 'application/pdf', headers: {} };
    },
  };
  return fake;
}
