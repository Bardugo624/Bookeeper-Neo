import { describe, expect, it } from 'vitest';
import { t } from '@bookeeper/i18n';
import { advanceNextCell, cellBox, meterWords, sheetPlan } from './sheetMath';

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

describe('meterWords', () => {
  const text = (w: { key: string; values: Record<string, number> }) => t('it', w.key, w.values);

  it('nothing_ticked', () => {
    expect(meterWords('dorso', 25, 0).key).toBe('labels.meter.none');
    expect(text(meterWords('dorso', 25, 0))).toBe('Nessuna etichetta scelta');
  });

  it('one_sheet', () => {
    expect(text(meterWords('dorso', 25, 20))).toBe('20 etichette, dalla casella 25');
    expect(text(meterWords('dorso', 1, 1))).toBe('1 etichetta, dalla casella 1');
  });

  it('two_sheets_with_a_started_sheet', () => {
    // 15 cells left on the started grande sheet (30–44), then 8 on a new one.
    expect(text(meterWords('grande', 30, 23))).toBe('30–44 sul foglio iniziato, 1–8 su un foglio nuovo');
  });

  it('more_sheets_with_a_started_sheet', () => {
    expect(text(meterWords('dorso', 30, 36 + 65 * 3 + 8))).toBe('30–65 sul foglio iniziato, poi 4 fogli, l\'ultimo fino alla 8');
    expect(text(meterWords('dorso', 30, 36 + 65 * 2 + 8))).toBe('30–65 sul foglio iniziato, poi 3 fogli, l\'ultimo fino alla 8');
  });

  it('new_sheets_without_a_started_one', () => {
    expect(text(meterWords('dorso', 1, 65 * 2 + 8))).toBe('3 fogli nuovi, l\'ultimo fino alla 8');
    expect(text(meterWords('dorso', 1, 70))).toBe('2 fogli nuovi, l\'ultimo fino alla 5');
  });

  it('english_words', () => {
    expect(t('en', 'labels.meter.two', meterWords('grande', 30, 23).values)).toBe('30–44 on the started sheet, 1–8 on a new sheet');
  });
});

describe('cellBox', () => {
  it('first_cell_sits_at_the_grid_corner_shifted_by_the_offset', () => {
    expect(cellBox('dorso', 1)).toMatchObject({ x: 4.75, y: 10.7, col: 0, row: 0 });
    expect(cellBox('dorso', 7, { x: 1, y: -1 })).toMatchObject({ col: 1, row: 1, x: 4.75 + 40.6 + 1, y: 10.7 + 21.2 - 1 });
  });
});
