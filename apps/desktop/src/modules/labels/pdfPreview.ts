// pdf.js comes from the reader package, served under /reader/foliate-js/vendor/pdfjs/.
const PDFJS = '/reader/foliate-js/vendor/pdfjs/pdf.mjs';
const WORKER = '/reader/foliate-js/vendor/pdfjs/pdf.worker.mjs';

interface PdfViewport {
  width: number;
  height: number;
}
interface PdfPage {
  getViewport(o: { scale: number }): PdfViewport;
  render(o: { canvasContext: CanvasRenderingContext2D; viewport: PdfViewport }): { promise: Promise<void>; cancel(): void };
}
interface PdfDocument {
  numPages: number;
  getPage(n: number): Promise<PdfPage>;
  destroy(): Promise<void>;
}
interface PdfJs {
  GlobalWorkerOptions: { workerSrc: string };
  getDocument(o: { data: Uint8Array }): { promise: Promise<PdfDocument> };
}

let lib: Promise<PdfJs> | null = null;
function load(): Promise<PdfJs> {
  lib ??= (import(/* @vite-ignore */ PDFJS) as Promise<PdfJs>).then((m) => {
    m.GlobalWorkerOptions.workerSrc = WORKER;
    return m;
  });
  lib.catch(() => (lib = null));
  return lib;
}

// The last document is kept so that flipping between sheets does not parse the PDF again.
let current: { bytes: Uint8Array; doc: Promise<PdfDocument> } | null = null;

async function documentOf(bytes: Uint8Array): Promise<PdfDocument> {
  if (current?.bytes === bytes) return current.doc;
  const old = current;
  const pdfjs = await load();
  // pdf.js hands the buffer to its worker, so it gets a copy: `bytes` stays usable for the save.
  const doc = pdfjs.getDocument({ data: bytes.slice() }).promise;
  current = { bytes, doc };
  void old?.doc.then((d) => d.destroy()).catch(() => undefined);
  return doc;
}

// One draw at a time per canvas: pdf.js refuses a second render() on a canvas still being drawn.
interface Draw {
  cancel: () => void;
  settled: Promise<unknown>;
}
const draws = new WeakMap<HTMLCanvasElement, Draw>();

/** The error of a draw that a newer one replaced: callers can ignore it. */
export class DrawSuperseded extends Error {
  constructor() {
    super('draw superseded');
    this.name = 'DrawSuperseded';
  }
}

/**
 * Draws page `pageIndex` (from 0) of the PDF onto `canvas`, at the density of the screen, and
 * returns the number of pages. The canvas keeps its CSS width; only its bitmap is sized here.
 */
export async function renderPdfPage(bytes: Uint8Array, pageIndex: number, canvas: HTMLCanvasElement): Promise<number> {
  const previous = draws.get(canvas);
  previous?.cancel();
  let superseded = false;
  let task: { promise: Promise<void>; cancel(): void } | null = null;
  const me: Draw = {
    cancel: () => {
      superseded = true;
      task?.cancel();
    },
    settled: Promise.resolve(),
  };
  draws.set(canvas, me);
  const run = async (): Promise<number> => {
    await previous?.settled;
    if (superseded) throw new DrawSuperseded();
    const doc = await documentOf(bytes);
    const page = await doc.getPage(Math.min(Math.max(pageIndex, 0), doc.numPages - 1) + 1);
    if (superseded) throw new DrawSuperseded();
    const base = page.getViewport({ scale: 1 });
    const dpr = window.devicePixelRatio || 1;
    const cssWidth = canvas.clientWidth || 560;
    const viewport = page.getViewport({ scale: (cssWidth / base.width) * dpr });
    canvas.width = Math.floor(viewport.width);
    canvas.height = Math.floor(viewport.height);
    const context = canvas.getContext('2d');
    if (!context) throw new Error('canvas 2d context unavailable');
    task = page.render({ canvasContext: context, viewport });
    try {
      await task.promise;
    } catch (error) {
      if (superseded) throw new DrawSuperseded();
      throw error;
    }
    return doc.numPages;
  };
  const result = run();
  me.settled = result.catch(() => undefined);
  return result;
}
