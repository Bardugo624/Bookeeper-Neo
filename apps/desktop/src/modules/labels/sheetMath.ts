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
