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
/** The started sheet of one format. */
export type LabelSheet = Omit<S['LabelSheet'], 'format'> & { format: LabelFormat };
/** A batch of labels; the schema types `format` and `lang` as plain strings. */
export type LabelBatch = Omit<S['LabelBatch'], 'format' | 'lang'> & { format: LabelFormat; lang: LabelLang };
export type LabelBatchItem = S['LabelBatchItem'];
export type LabelBatchCreated = { batch: LabelBatch; skipped: number };
export type NewLabelBatch = Omit<S['NewBatchRequest'], 'format' | 'lang'> & { format: LabelFormat; lang?: LabelLang };
export type LabelBatchAnswer = { redo: number[]; not_out: number[] };
export type LabelEntry = S['LabelEntry'];
export type LabelShelf = S['LabelShelf'];
export type LabelEntries = S['LabelEntries'];
/** The body of `POST /labels/entries`: exactly one of `books`, `shelf` and `batch`. */
export type LabelEntriesRequest = S['EntriesRequest'];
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
    async labelSheets() {
      return unwrap<{ sheets: LabelSheet[] }>(await t.request('GET', `${P}/labels/sheets`));
    },
    async setLabelSheet(format: LabelFormat, nextCell: number, onlyIfUnset = false) {
      return unwrap<LabelSheet>(
        await t.request('PUT', `${P}/labels/sheets/${enc(format)}`, { next_cell: nextCell, only_if_unset: onlyIfUnset }),
      );
    },
    async createLabelBatch(body: NewLabelBatch) {
      return unwrap<LabelBatchCreated>(await t.request('POST', `${P}/labels/batches`, body));
    },
    async labelBatches() {
      return unwrap<{ batches: LabelBatch[] }>(await t.request('GET', `${P}/labels/batches`));
    },
    async labelBatchItems(id: string) {
      return unwrap<{ items: LabelBatchItem[] }>(await t.request('GET', `${P}/labels/batches/${enc(id)}/items`));
    },
    /** The PDF of a batch, shifted by `offset` millimetres (from -5 to 5). */
    async labelBatchPdf(id: string, offset: { x: number; y: number } = { x: 0, y: 0 }): Promise<Uint8Array> {
      const path = `${P}/labels/batches/${enc(id)}/pdf?x=${offset.x}&y=${offset.y}`;
      return okRaw(await raw(t, { method: 'GET', path })).bytes;
    },
    async answerLabelBatch(id: string, answer: LabelBatchAnswer) {
      return unwrap<LabelBatch>(await t.request('POST', `${P}/labels/batches/${enc(id)}/answer`, answer));
    },
    async undoLabelBatch(id: string) {
      return unwrap<LabelBatch>(await t.request('POST', `${P}/labels/batches/${enc(id)}/undo`));
    },
    async discardLabelBatch(id: string) {
      unwrapEmpty(await t.request('DELETE', `${P}/labels/batches/${enc(id)}`));
    },
    async labelEntries(body: LabelEntriesRequest) {
      return unwrap<LabelEntries>(await t.request('POST', `${P}/labels/entries`, body));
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
