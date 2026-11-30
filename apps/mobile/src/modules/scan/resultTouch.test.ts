import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

it('result_sheet_passes_touch_to_the_source_list', () => {
  const src = readFileSync('src/modules/scan/ResultSheet.tsx', 'utf8');
  expect(src).toMatch(/<SourceList\s+touch\b/);
});
