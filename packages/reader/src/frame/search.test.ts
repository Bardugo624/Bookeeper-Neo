import { describe, expect, it, vi } from 'vitest';
import type { FromFrame } from '../engine/protocol';
import type { SectionMap } from './sections';
import { runSearch, type SearchableView } from './search';

const HITS = 500;
const now = () => Promise.resolve();

/** As foliate-js does: a search first forgets every hit, then finds a chapter's hits one step at a time. */
class FakeView implements SearchableView {
  book;
  marks: string[] = [];
  found: string[] = [];
  constructor(
    readonly hits: number[],
    readonly cost = 0,
  ) {
    this.book = { sections: hits.map((n) => (n < 0 ? {} : { createDocument: () => undefined })) };
  }
  clearSearch() {
    this.marks = [];
  }
  getProgressOf(index: number) {
    return { tocItem: index === 0 ? { label: 'Capitolo' } : null };
  }
  async *search({ index }: { index: number }) {
    this.clearSearch();
    await now();
    for (let i = 0; i < this.hits[index]!; i++) {
      const end = performance.now() + this.cost;
      while (performance.now() < end);
      const cfi = `cfi-${index}-${i}`;
      this.found.push(cfi);
      this.marks.push(cfi);
      yield { cfi, excerpt: { pre: 'a', match: `m${i}`, post: 'b' } };
    }
    yield 'done' as const;
  }
}

const map = { fractionOf: (index: number) => index / 4 } as unknown as SectionMap;

async function run(view: SearchableView, breathe: () => Promise<void> = now, cancelled = () => false) {
  const sent: FromFrame[] = [];
  await runSearch(view, map, 1, 'q', { drawOptions: {} }, (m) => sent.push(m), cancelled, undefined, breathe);
  return sent;
}
const cfis = (sent: FromFrame[]) => sent.flatMap((m) => (m.type === 'search-result' ? [m.cfi] : []));

describe('runSearch', () => {
  it('a_chapter_with_many_hits_is_found_a_slice_at_a_time', async () => {
    // Each hit costs a little real time: the 8 ms budget runs out several times inside the chapter.
    const view = new FakeView([HITS], 0.1);
    const foundAt: number[] = [];
    await run(view, async () => void foundAt.push(view.found.length));
    expect(foundAt.length).toBeGreaterThan(3);
    // The page came back while the chapter was still being searched, not only after.
    expect(foundAt[0]).toBeLessThan(HITS / 2);
  });

  it('results_keep_their_order_place_and_progress', async () => {
    const sent = await run(new FakeView([2, -1, 1, 0]));
    expect(cfis(sent)).toEqual(['cfi-0-0', 'cfi-0-1', 'cfi-2-0']);
    expect(sent.flatMap((m) => (m.type === 'search-result' ? [[m.fraction, m.sectionLabel]] : []))).toEqual([[0, 'Capitolo'], [0, 'Capitolo'], [0.5, null]]);
    expect(sent.flatMap((m) => (m.type === 'search-progress' ? [m.fraction] : []))).toEqual([0.25, 0.75, 1]);
    expect(sent.at(-1)).toEqual({ type: 'search-done', id: 1 });
  });

  it('a_chapter_does_not_take_off_the_marks_of_the_others', async () => {
    const view = new FakeView([2, 2]);
    await run(view);
    expect(view.marks).toEqual(['cfi-0-0', 'cfi-0-1', 'cfi-1-0', 'cfi-1-1']);
    view.clearSearch();
    expect(view.marks).toEqual([]);
  });

  it('a_cancelled_search_asks_for_nothing_more', async () => {
    const view = new FakeView([HITS, HITS], 0.1);
    let stop = false;
    const sent = await run(
      view,
      vi.fn(async () => {
        stop = true;
      }),
      () => stop,
    );
    const found = view.found.length;
    expect(found).toBeLessThan(HITS);
    expect(cfis(sent)).toHaveLength(found);
    expect(sent.some((m) => m.type === 'search-done')).toBe(false);
  });
});
