import { describe, expect, it } from 'vitest';
import type { LabelBook } from '@bookeeper/api';
import { bookEntry, buildGroups, entryOf, selectedItems, type LabelsData } from './useLabelsQueue';

function book(id: string, over: Partial<LabelBook> = {}): LabelBook {
  return { book_id: id, title: id, authors: [], progressive_number: null, location: null, printed: null, reason: 'new', ...over };
}
const spot = { shelf_id: 's1', shelf_name: 'Mobile', room_name: null, label_code: 1, row: 1, slot: 1 };
const data = (books: LabelBook[]): LabelsData => ({ books, rows: [], lastPrintedAt: null });

describe('buildGroups', () => {
  it('unplaced_books_have_their_own_group', () => {
    const groups = buildGroups(
      data([book('a', { location: spot }), book('b', { reason: 'moved', location: spot, printed: { label_code: 2, row: 1, printed_at: 1 } }), book('c')]),
      false,
      null,
    );
    expect(groups.map((g) => [g.id, g.entries.map((e) => e.key)])).toEqual([
      ['new', ['b:a']],
      ['moved', ['b:b']],
      ['unplaced', ['b:c']],
    ]);
  });

  it('a_moved_book_without_a_place_stays_in_moved', () => {
    const groups = buildGroups(data([book('m', { reason: 'moved', printed: { label_code: 2, row: 1, printed_at: 1 } })]), false, null);
    expect(groups.map((g) => g.id)).toEqual(['moved']);
  });

  it('a_chosen_set_is_one_group_in_the_servers_order', () => {
    const entries = [
      entryOf({ kind: 'shelf', shelf: { shelf_id: 's1', shelf_name: 'Mobile', room_name: null, label_code: 1, rows: 2 } }),
      entryOf({ kind: 'row', row: { shelf_id: 's1', shelf_name: 'Mobile', room_name: null, label_code: 1, row: 1 } }),
      bookEntry(book('z', { location: spot })),
      bookEntry(book('a', { location: spot })),
    ];
    const groups = buildGroups({ books: [], rows: [], lastPrintedAt: null, entries }, true, null);
    expect(groups).toHaveLength(1);
    expect(groups[0]!.entries.map((e) => e.key)).toEqual(['s:s1', 'r:s1:1', 'b:z', 'b:a']);
    expect(selectedItems(groups, new Set(['b:a']))).toEqual([{ shelf: { label_code: 1 } }, { row: { label_code: 1, row: 1 } }, { book: 'z' }]);
  });
});
