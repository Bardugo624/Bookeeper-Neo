import { P, S, enc, encodeJson, JSON_CT, okRaw, raw, unwrap, unwrapEmpty, type Transport } from './util';

export type LabelsRequest = S['LabelsRequest'];
export type LabelQueue = S['LabelQueue'];
export type LabelBook = S['LabelBook'];
export type LabelRow = S['LabelRow'];
export type LabelLocation = S['LabelLocation'];
export type LabelPrinted = S['LabelPrinted'];
export type LabelReason = S['LabelReason'];
export type LabelCount = S['LabelCount'];
export type LabelBooks = S['LabelBooks'];
export type SheetMode = S['SheetMode'];
export type SheetItem = S['SheetItem'];
export type PrintedRequest = S['PrintedRequest'];
export type ResolvedCode = S['ResolvedCode'];
export type LabelFormat = 'dorso' | 'striscia' | 'grande';
export type LabelLang = 'it' | 'en';
/** The body of `POST /labels/sheet`; the schema types `format` and `lang` as plain strings. */
export type SheetRequest = Omit<S['SheetRequest'], 'format' | 'lang'> & { format: LabelFormat; lang?: LabelLang };
export type SheetResult = { bytes: Uint8Array; count: number; numbered: number; skipped: number };

function header(h: Record<string, string>, name: string): number {
  const n = Number(h[name]);
  return Number.isFinite(n) ? n : 0;
}

export function labelsApi(t: Transport) {
  return {
    async labelsQueue() {
      return unwrap<LabelQueue>(await t.request('GET', `${P}/labels/queue`));
    },
    async labelsCount() {
      return unwrap<LabelCount>(await t.request('GET', `${P}/labels/count`));
    },
    async labelsBooks(bookIds: string[]) {
      return unwrap<LabelBooks>(await t.request('POST', `${P}/labels/books`, { book_ids: bookIds }));
    },
    async labelsSheet(body: SheetRequest): Promise<SheetResult> {
      const r = okRaw(
        await raw(t, { method: 'POST', path: `${P}/labels/sheet`, body: encodeJson(body), contentType: JSON_CT }),
      );
      return {
        bytes: r.bytes,
        count: header(r.headers, 'x-labels-count'),
        numbered: header(r.headers, 'x-labels-numbered'),
        skipped: header(r.headers, 'x-labels-skipped'),
      };
    },
    async labelsPrinted(body: PrintedRequest) {
      unwrapEmpty(await t.request('POST', `${P}/labels/printed`, body));
    },
    async resolveLabel(code: string) {
      return unwrap<ResolvedCode>(await t.request('GET', `${P}/labels/resolve?code=${enc(code)}`));
    },
    /** The old address: use `labelsSheet`. */
    async labelsPdf(bookIds: string[]) {
      const r = okRaw(
        await raw(t, { method: 'POST', path: `${P}/labels/pdf`, body: encodeJson({ book_ids: bookIds }), contentType: JSON_CT }),
      );
      return { bytes: r.bytes, skipped: header(r.headers, 'x-labels-skipped') };
    },
  };
}
