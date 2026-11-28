import { expect, it } from 'vitest';
import { Book3D, BookCover, FillBar, ProgressRing, StatCard, SourceList, clothTone } from '@bookeeper/ui/book';

it('exposes the book entry point', () => {
  for (const x of [clothTone, BookCover, Book3D, ProgressRing, FillBar, StatCard, SourceList]) expect(typeof x).toBe('function');
});
