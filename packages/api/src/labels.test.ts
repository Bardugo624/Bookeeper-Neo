import { describe, expect, it } from 'vitest';
import { createClient, type RawRequest, type RawResponse, type Transport } from './index';

const raw = (status: number, bytes: Uint8Array = new Uint8Array(), headers: Record<string, string> = {}): RawResponse => ({
  status,
  bytes,
  contentType: null,
  headers,
});

function mk(body: unknown = {}, res: RawResponse = raw(200)) {
  const calls: unknown[][] = [];
  const rawCalls: RawRequest[] = [];
  const t: Transport = {
    request: async (...a) => {
      calls.push(a);
      return { status: a[0] === 'POST' && String(a[1]).endsWith('/printed') ? 204 : 200, body };
    },
    requestRaw: async (r) => {
      rawCalls.push(r);
      return res;
    },
  };
  return { c: createClient(t), calls, rawCalls };
}

const sheetBody = {
  mode: 'print' as const,
  format: 'dorso' as const,
  first_cell: 3,
  offset_mm: { x: 0, y: -1 },
  outlines: true,
  items: [{ book: 'b1' }, { row: { label_code: 12, row: 3 } }],
};

describe('labels client', () => {
  it('labelsQueue and labelsCount are GETs', async () => {
    const { c, calls } = mk({ books: [], rows: [], last_printed_at: null });
    await c.labelsQueue();
    await c.labelsCount();
    expect(calls.map((x) => x.slice(0, 2))).toEqual([
      ['GET', '/api/v1/labels/queue'],
      ['GET', '/api/v1/labels/count'],
    ]);
  });
  it('labelsBooks posts the ids', async () => {
    const { c, calls } = mk({ books: [] });
    await c.labelsBooks(['a', 'b']);
    expect(calls[0]).toEqual(['POST', '/api/v1/labels/books', { book_ids: ['a', 'b'] }]);
  });
  it('labelsSheet posts the request and reads the three headers', async () => {
    const { c, rawCalls } = mk(
      {},
      raw(200, new Uint8Array([1, 2]), { 'x-labels-count': '5', 'x-labels-numbered': '2', 'x-labels-skipped': '1' }),
    );
    const r = await c.labelsSheet(sheetBody);
    expect(r).toEqual({ bytes: new Uint8Array([1, 2]), count: 5, numbered: 2, skipped: 1 });
    expect(rawCalls[0]).toMatchObject({ method: 'POST', path: '/api/v1/labels/sheet' });
    expect(JSON.parse(new TextDecoder().decode(rawCalls[0].body as Uint8Array))).toEqual(sheetBody);
  });
  it('labelsSheet counts missing headers as 0 and maps errors', async () => {
    const r = await mk({}, raw(200)).c.labelsSheet(sheetBody);
    expect([r.count, r.numbered, r.skipped]).toEqual([0, 0, 0]);
    const err = raw(422, new TextEncoder().encode(JSON.stringify({ error_code: 'validation', message: 'x' })));
    await expect(mk({}, err).c.labelsSheet(sheetBody)).rejects.toMatchObject({ status: 422, code: 'validation' });
  });
  it('labelsPrinted posts and returns nothing', async () => {
    const { c, calls } = mk(null);
    await expect(c.labelsPrinted({ books: ['a'], rows: [{ label_code: 1, row: 2 }] })).resolves.toBeUndefined();
    expect(calls[0]).toEqual(['POST', '/api/v1/labels/printed', { books: ['a'], rows: [{ label_code: 1, row: 2 }] }]);
  });
  it('resolveLabel encodes the code', async () => {
    const { c, calls } = mk({ kind: 'book', book_id: 'b', title: 'T' });
    await c.resolveLabel('SH:12.3');
    expect(calls[0].slice(0, 2)).toEqual(['GET', '/api/v1/labels/resolve?code=SH%3A12.3']);
  });
  it('labelsPdf keeps the old path', async () => {
    const { c, rawCalls } = mk({}, raw(200, new Uint8Array(), { 'x-labels-skipped': '4' }));
    expect((await c.labelsPdf(['a'])).skipped).toBe(4);
    expect(rawCalls[0]).toMatchObject({ method: 'POST', path: '/api/v1/labels/pdf' });
  });
});
