import { describe, expect, it, vi } from 'vitest';
import type { FromFrame } from '../engine/protocol';
import type { SectionMap } from './sections';
import { runSearch, type SearchableView } from './search';

const HITS = 500;

function viewWith(hits: number, onResolve?: () => void): SearchableView {
  const subitems = Array.from({ length: hits }, (_, i) => ({
    cfi: `cfi-${i}`,
    excerpt: { pre: 'a', match: `m${i}`, post: 'b' },
  }));
  return {
    async *search() {
      yield { progress: 0.5 };
      yield { label: 'Capitolo', subitems };
      yield 'done' as const;
    },
    clearSearch() {},
    resolveCFI() {
      onResolve?.();
      return { index: 0 };
    },
  };
}

const map = { fractionOf: () => 0.25 } as unknown as SectionMap;

async function run(view: SearchableView, breathe?: () => Promise<void>) {
  const sent: FromFrame[] = [];
  await runSearch(view, map, 1, 'q', { drawOptions: {} }, (m) => sent.push(m), () => false, undefined, breathe);
  return sent;
}

describe('runSearch', () => {
  it('a_chapter_with_many_hits_breathes_between_batches', async () => {
    const breathe = vi.fn(() => Promise.resolve());
    // Each hit costs a little real time, so the 8 ms budget runs out several times inside the chapter.
    const view = viewWith(HITS, () => {
      const end = performance.now() + 0.1;
      while (performance.now() < end);
    });
    await run(view, breathe);
    // Two breathes belong to the steps (progress, chapter); everything above is from inside the chapter.
    expect(breathe.mock.calls.length).toBeGreaterThan(3);
  });

  it('results_keep_their_order_and_count', async () => {
    const sent = await run(viewWith(HITS), () => Promise.resolve());
    const results = sent.filter((m) => m.type === 'search-result');
    expect(results).toHaveLength(HITS);
    expect(results.map((m) => (m.type === 'search-result' ? m.cfi : ''))).toEqual(Array.from({ length: HITS }, (_, i) => `cfi-${i}`));
    expect(sent[sent.length - 1]).toEqual({ type: 'search-done', id: 1 });
  });
});
