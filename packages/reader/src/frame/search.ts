import type { FromFrame } from '../engine/protocol';
import type { SectionMap } from './sections';

interface Excerpt {
  pre: string;
  match: string;
  post: string;
}
type Step = 'done' | { cfi: string; excerpt: Excerpt };

/** The parts of foliate-js's `View` a search needs. */
export interface SearchableView {
  book: { sections: readonly { createDocument?: unknown }[] };
  /** With `index`, one chapter: a step for each hit, found only when the step is asked for. */
  search(opts: { query: string; index: number; drawOptions?: unknown; draw?: unknown }): AsyncIterable<Step>;
  clearSearch(): void;
  getProgressOf(index: number): { tocItem?: { label?: string } | null };
}

const defaultBreathe = () => new Promise<void>((resolve) => setTimeout(resolve, 0));
/** Work done in a row beyond this holds up a page turn; the loop over a chapter's hits gives the page back by then. */
const SLICE_MS = 8;

/**
 * Searches one chapter and keeps the hits of the others. foliate-js forgets every hit when a search begins, and its
 * search of the whole book finds a chapter's hits all in one task. Its first act is `clearSearch()`, before anything
 * asynchronous: that one call is put aside, so a search started meanwhile still clears for real.
 */
function searchChapter(view: SearchableView, opts: Parameters<SearchableView['search']>[0]): AsyncIterable<Step> {
  const steps = view.search(opts)[Symbol.asyncIterator]();
  const own = Object.getOwnPropertyDescriptor(view, 'clearSearch');
  Object.defineProperty(view, 'clearSearch', { configurable: true, value: () => {} });
  let first: Promise<IteratorResult<Step>> | null;
  try {
    first = steps.next();
  } finally {
    if (own) Object.defineProperty(view, 'clearSearch', own);
    else delete (view as Partial<SearchableView>).clearSearch;
  }
  return {
    [Symbol.asyncIterator]: () => ({
      next: () => {
        const step = first ?? steps.next();
        first = null;
        return step;
      },
      return: async () => (await steps.return?.()) ?? { done: true, value: undefined },
    }),
  };
}

/**
 * Runs one search, on marks already cleared, and reports it as messages. Between two chapters, and every few milliseconds inside one, it gives
 * the page back to the browser, so a long book never holds up a page turn. Stops at the first step after
 * `cancelled()` turns true.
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
    const { sections } = view.book;
    for (const [index, { createDocument }] of sections.entries()) {
      if (!createDocument) continue;
      let sliceStart = performance.now();
      const sectionLabel = view.getProgressOf(index).tocItem?.label || null;
      let fraction = 0;
      try {
        fraction = map.fractionOf(index, 0);
      } catch {
        // A hit whose section cannot be placed still counts; it sits at the start of the book.
      }
      for await (const step of searchChapter(view, { query, index, ...draw })) {
        if (cancelled()) return;
        if (step === 'done') break;
        onHit?.(step.cfi);
        const { pre, match, post } = step.excerpt;
        send({ type: 'search-result', id, cfi: step.cfi, fraction, sectionLabel, pre, match, post });
        if (performance.now() - sliceStart >= SLICE_MS) {
          await breathe();
          // Before the next hit is asked for: a hit found after a new search began would draw its mark.
          if (cancelled()) return;
          sliceStart = performance.now();
        }
      }
      if (cancelled()) return;
      send({ type: 'search-progress', id, fraction: (index + 1) / sections.length });
      await breathe();
      if (cancelled()) return;
    }
  } catch (e) {
    console.error(e);
  } finally {
    if (!cancelled()) send({ type: 'search-done', id });
  }
}
