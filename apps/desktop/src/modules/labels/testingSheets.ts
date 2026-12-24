import type { LabelSheet } from '@bookeeper/api';
import { ok } from '../../session/fixtures';

/** A fake server for `/labels/sheets`, for the tests of this module. */
export interface FakeSheets {
  sheets: LabelSheet[];
  /** Every `PUT`, in order. */
  puts: { format: string; next_cell: number; only_if_unset: boolean }[];
  /** When set, a `PUT` answers with this status. */
  failPut?: number;
  /** When set, `GET` answers 404 (an old server). */
  old?: boolean;
  /** Answers the request when it is about the sheets; `undefined` otherwise. */
  handle(req: { method: string; path: string; body?: unknown }): ReturnType<typeof ok> | undefined;
}

export function fakeSheets(start: Partial<Record<LabelSheet['format'], number>> = {}, by: string | null = null): FakeSheets {
  const at = (n: number | undefined) => (n === undefined ? null : 1_700_000_000);
  const fake: FakeSheets = {
    sheets: (['dorso', 'striscia', 'grande'] as const).map((format) => ({
      format,
      next_cell: start[format] ?? 1,
      updated_at: at(start[format]),
      updated_by: start[format] === undefined ? null : by,
    })),
    puts: [],
    handle(req) {
      const path = new URL(req.path, 'http://x').pathname;
      if (path === '/api/v1/labels/sheets') {
        if (fake.old) return { status: 404, body: { error_code: 'not_found', message: 'x' } };
        return ok({ sheets: fake.sheets });
      }
      const m = /^\/api\/v1\/labels\/sheets\/(\w+)$/.exec(path);
      if (m && req.method === 'PUT') {
        const body = req.body as { next_cell: number; only_if_unset: boolean };
        fake.puts.push({ format: m[1]!, next_cell: body.next_cell, only_if_unset: body.only_if_unset });
        if (fake.failPut) return { status: fake.failPut, body: { error_code: 'internal', message: 'x' } };
        const row = fake.sheets.find((s) => s.format === m[1])!;
        if (!(body.only_if_unset && row.updated_at !== null)) {
          row.next_cell = body.next_cell;
          row.updated_at = 1_700_000_100;
        }
        return ok(row);
      }
      return undefined;
    },
  };
  return fake;
}
