import type { FromFrame } from '../engine/protocol';
import type { SectionMap } from './sections';

interface Excerpt {
  pre: string;
  match: string;
  post: string;
}
type Step = 'done' | { progress: number } | { label?: string; subitems: { cfi: string; excerpt: Excerpt }[] };

export interface SearchableView {
  search(opts: { query: string; drawOptions?: unknown; draw?: unknown }): AsyncIterable<Step>;
  clearSearch(): void;
  resolveCFI(cfi: string): { index: number } | Promise<{ index: number }>;
}

const defaultBreathe = () => new Promise<void>((resolve) => setTimeout(resolve, 0));
/** Work done in a row beyond this holds up a page turn; the loop over a chapter's hits gives the page back by then. */
const SLICE_MS = 8;

/**
 * Runs one search and reports it as messages. Between two steps it gives the page back to the browser, so a long
 * book never holds up a page turn. Stops at the first step after `cancelled()` turns true.
 */
export async function runSearch(
  view: SearchableView,
  map: SectionMap,
  id: number,
  query: string,
  draw: { drawOptions: unknown; draw?: unknown },
  send: (msg: FromFrame) => void,
  cancelled: () => boolean,
  onHit?: (cfi: string) => void,
  breathe: () => Promise<void> = defaultBreathe,
): Promise<void> {
  try {
    let sliceStart = performance.now();
    for await (const step of view.search({ query, ...draw })) {
      if (cancelled()) return;
      if (step === 'done') break;
      if ('progress' in step) {
        send({ type: 'search-progress', id, fraction: step.progress });
      } else {
        for (const item of step.subitems) {
          onHit?.(item.cfi);
          let fraction = 0;
          try {
            fraction = map.fractionOf((await view.resolveCFI(item.cfi)).index, 0);
          } catch {
            // A hit whose section cannot be placed still counts; it sits at the start of the book.
          }
          if (cancelled()) return;
          send({
            type: 'search-result',
            id,
            cfi: item.cfi,
            fraction,
            sectionLabel: step.label || null,
            pre: item.excerpt.pre,
            match: item.excerpt.match,
            post: item.excerpt.post,
          });
          if (performance.now() - sliceStart >= SLICE_MS) {
            await breathe();
            if (cancelled()) return;
            sliceStart = performance.now();
          }
        }
      }
      await breathe();
      sliceStart = performance.now();
      // Before the iterator is asked for another step: a step done after a new search began would draw its marks.
      if (cancelled()) return;
    }
  } catch (e) {
    console.error(e);
  } finally {
    if (!cancelled()) send({ type: 'search-done', id });
  }
}
