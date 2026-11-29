import { describe, expect, it } from 'vitest';
import { advanceNextCell, sheetPlan } from './sheetMath';

describe('sheetPlan', () => {
  it('one_sheet_from_cell_25', () => {
    const p = sheetPlan('dorso', 25, 22);
    expect(p).toEqual({ used: 24, sheets: 1, lastSheetCells: 46, free: 19, from: 25, to: 46 });
  });

  it('several_sheets', () => {
    const p = sheetPlan('dorso', 1, 319);
    expect(p.sheets).toBe(5);
    expect(p.lastSheetCells).toBe(59);
    expect(p.free).toBe(6);
  });

  it('exactly_full_sheet_starts_a_new_one_next_time', () => {
    const p = sheetPlan('dorso', 1, 65);
    expect(p).toMatchObject({ sheets: 1, lastSheetCells: 65, free: 0 });
    expect(advanceNextCell('dorso', 1, 65)).toBe(1);
  });
});

describe('advanceNextCell', () => {
  it('advance_wraps', () => {
    expect(advanceNextCell('dorso', 25, 22)).toBe(47);
    expect(advanceNextCell('dorso', 60, 10)).toBe(5);
    expect(advanceNextCell('grande', 1, 100)).toBe(13);
  });
});
