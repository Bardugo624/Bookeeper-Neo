import type { LabelFormat } from '@bookeeper/api';

export type FormatId = LabelFormat;

export interface SheetFormatInfo {
  id: FormatId;
  /** Label size, mm (rounded, for the menu). */
  w: number;
  h: number;
  perSheet: number;
}

export const FORMAT_IDS: readonly FormatId[] = ['dorso', 'striscia', 'grande'];

export const FORMATS: Record<FormatId, SheetFormatInfo> = {
  dorso: { id: 'dorso', w: 38, h: 21, perSheet: 65 },
  striscia: { id: 'striscia', w: 46, h: 11, perSheet: 84 },
  grande: { id: 'grande', w: 48, h: 25, perSheet: 44 },
};

export interface SheetPlan {
  /** Cells already used on the first sheet. */
  used: number;
  sheets: number;
  /** Cells filled on the last sheet, the ones before this print included. */
  lastSheetCells: number;
  /** Cells left free on the last sheet. */
  free: number;
  /** First cell of this print (on the first sheet). */
  from: number;
  /** Last cell of this print (on the last sheet). */
  to: number;
}

/** Where `count` labels land on sheets of `format`, starting at `nextCell` (1-based). */
export function sheetPlan(format: FormatId, nextCell: number, count: number): SheetPlan {
  const per = FORMATS[format].perSheet;
  const used = Math.min(Math.max(Math.trunc(nextCell) - 1, 0), per - 1);
  const n = Math.max(Math.trunc(count), 0);
  let sheets = 1;
  let lastSheetCells = used + n;
  if (used + n > per) {
    sheets = 1 + Math.ceil((used + n - per) / per);
    lastSheetCells = used + n - per * (sheets - 1);
  }
  return { used, sheets, lastSheetCells, free: per - lastSheetCells, from: used + 1, to: lastSheetCells };
}

/** The next free cell after printing `count` labels from `firstCell`; wraps to the next sheet. */
export function advanceNextCell(format: FormatId, firstCell: number, count: number): number {
  const per = FORMATS[format].perSheet;
  return ((((firstCell - 1 + count) % per) + per) % per) + 1;
}

/** One sheet's grid, mm, on A4 (the core's table, `crates/bookeeper-core/src/labels`). */
export interface Grid {
  cols: number;
  w: number;
  h: number;
  left: number;
  top: number;
  pitchX: number;
  pitchY: number;
}

export const A4 = { w: 210, h: 297 } as const;

export const GRID: Record<FormatId, Grid> = {
  dorso: { cols: 5, w: 38.1, h: 21.2, left: 4.75, top: 10.7, pitchX: 40.6, pitchY: 21.2 },
  striscia: { cols: 4, w: 46, h: 11.1, left: 5.95, top: 15.95, pitchX: 50.7, pitchY: 12.7 },
  grande: { cols: 4, w: 48, h: 25, left: 9, top: 11, pitchX: 48, pitchY: 25 },
};

/** Where cell `n` (1-based) sits on the A4 page, mm, shifted by `offset`. */
export function cellBox(format: FormatId, n: number, offset = { x: 0, y: 0 }) {
  const g = GRID[format];
  const i = n - 1;
  return {
    x: g.left + (i % g.cols) * g.pitchX + offset.x,
    y: g.top + Math.floor(i / g.cols) * g.pitchY + offset.y,
    w: g.w,
    h: g.h,
    col: i % g.cols,
    row: Math.floor(i / g.cols),
  };
}

/** A text of the meter: the i18n key and its values (`count` picks the plural form). */
export interface MeterWords {
  key: string;
  values: Record<string, number>;
}

/**
 * The words of the meter for `count` labels from `nextCell`: the key under `labels.meter` and its values.
 * «Started» means the print begins on a sheet already in hand (`nextCell` > 1).
 */
export function meterWords(format: FormatId, nextCell: number, count: number): MeterWords {
  if (count <= 0) return { key: 'labels.meter.none', values: { count: 0 } };
  const per = FORMATS[format].perSheet;
  const plan = sheetPlan(format, nextCell, count);
  const started = plan.used > 0;
  if (plan.sheets === 1) {
    return { key: 'labels.meter.one', values: { count, n: count, from: plan.from } };
  }
  if (!started) {
    return { key: 'labels.meter.newSheets', values: { count: plan.sheets, sheets: plan.sheets, last: plan.lastSheetCells } };
  }
  if (plan.sheets === 2) {
    return { key: 'labels.meter.two', values: { count: plan.sheets, from: plan.from, to: per, last: plan.lastSheetCells } };
  }
  const more = plan.sheets - 1;
  return { key: 'labels.meter.many', values: { count: more, from: plan.from, to: per, sheets: more, last: plan.lastSheetCells } };
}
