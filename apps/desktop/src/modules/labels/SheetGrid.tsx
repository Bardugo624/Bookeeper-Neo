import { useRef, useState } from 'react';
import { A4, GRID, FORMATS, cellBox, type FormatId } from './sheetMath';
import styles from './SheetGrid.module.css';

export type CellState = 'used' | 'start' | 'free' | 'mine' | 'redo';

export interface SheetGridProps {
  format: FormatId;
  offset?: { x: number; y: number };
  /** The name of the group. */
  label: string;
  cell(n: number): { name: string; state: CellState; disabled?: boolean; pressed?: boolean };
  /** Click, Enter, Space: never the arrows alone. */
  onChoose(n: number): void;
  /** Text of the tag on the `start` cell (not read: the cell's name says it). */
  startTag?: string;
}

/**
 * The cells of one sheet, drawn over a positioned parent that has the sheet's A4 proportions.
 * One Tab stop: the arrows, Home and End move the focus, Enter or Space choose.
 */
export function SheetGrid({ format, offset = { x: 0, y: 0 }, label, cell, onChoose, startTag }: SheetGridProps) {
  const per = FORMATS[format].perSheet;
  const cols = GRID[format].cols;
  const root = useRef<HTMLDivElement>(null);
  const cells = Array.from({ length: per }, (_, i) => cell(i + 1));
  // The one cell that takes Tab: the last one focused, until the start moves; else the start, else the first.
  const start = cells.findIndex((c) => c.state === 'start') + 1;
  const [last, setLast] = useState<{ cell: number; start: number } | null>(null);
  const focused = last?.start === start ? last.cell : null;
  const fallback = start || cells.findIndex((c) => c.pressed) + 1 || cells.findIndex((c) => !c.disabled) + 1 || 1;
  const stop = focused !== null && focused <= per ? focused : fallback;

  const move = (n: number) => {
    setLast({ cell: n, start });
    root.current?.querySelector<HTMLButtonElement>(`[data-cell="${n}"]`)?.focus();
  };
  const onKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>, n: number) => {
    const target = {
      ArrowLeft: n % cols === 1 ? n : n - 1,
      ArrowRight: n % cols === 0 ? n : n + 1,
      ArrowUp: n - cols,
      ArrowDown: n + cols,
      Home: 1,
      End: per,
    }[e.key];
    if (target === undefined) return;
    e.preventDefault();
    if (target < 1 || target > per || target === n) return;
    move(target);
  };
  const pct = (mm: number, whole: number) => `${(mm / whole) * 100}%`;

  return (
    <div ref={root} className={styles.grid} role="group" aria-label={label}>
      {cells.map((c, i) => {
        const n = i + 1;
        const box = cellBox(format, n, offset);
        return (
          <button
            key={n}
            type="button"
            className={`${styles.cell} ${styles[c.state]}`}
            data-cell={n}
            data-state={c.state}
            aria-label={c.name}
            aria-pressed={c.pressed}
            aria-disabled={c.disabled || undefined}
            tabIndex={n === stop ? 0 : -1}
            style={{ left: pct(box.x, A4.w), top: pct(box.y, A4.h), width: pct(box.w, A4.w), height: pct(box.h, A4.h) }}
            onFocus={() => setLast({ cell: n, start })}
            onKeyDown={(e) => onKeyDown(e, n)}
            onClick={() => {
              if (!c.disabled) onChoose(n);
            }}
          >
            {c.state === 'start' && startTag ? (
              <span className={styles.tag} aria-hidden="true" data-h={box.x < A4.w / 2 ? 'left' : 'right'} data-v="above">
                {startTag}
              </span>
            ) : null}
          </button>
        );
      })}
    </div>
  );
}
