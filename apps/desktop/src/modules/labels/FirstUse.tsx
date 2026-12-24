import { useState } from 'react';
import type { ShelfOut } from '@bookeeper/api';
import { useLocale, useT } from '../../app';
import { cx } from '../../kit/cx';
import type { Unit } from './useLabelsQueue';
import styles from './LabelsPage.module.css';

/** Cells of the sheet the first estimate counts on: the default format, `dorso`. */
const CELLS_PER_SHEET = 65;
/** Cabinets named before the rest fold into «Altri N mobili». */
const NAMED = 3;

export interface FirstUseProps {
  units: Unit[];
  /** Cabinets of the library, for the number of shelves; absent when they could not be read. */
  shelves?: ShelfOut[];
  /** The cabinet picked in the filter, if any. */
  selected: string | null;
  onPick(shelfId: string | null): void;
}

/** «Un mobile alla volta»: before any print, the cabinets to start from. Picking one is picking it in the filter. */
export function FirstUse({ units, shelves, selected, onPick }: FirstUseProps) {
  const t = useT();
  const locale = useLocale();
  const [expanded, setAll] = useState(false);
  // One cabinet left over takes the place of its own «Altri N» card.
  // A cabinet picked in the filter that would fold into «Altri N» opens the list so its card shows.
  const all = expanded || units.length === NAMED + 1 || units.findIndex((u) => u.shelfId === selected) >= NAMED;
  const num = (n: number) => n.toLocaleString(locale);
  const named = all ? units : units.slice(0, NAMED);
  const rest = all ? [] : units.slice(NAMED);
  const sheets = (n: number) => t('labels.counts.sheets', { count: Math.ceil(n / CELLS_PER_SHEET), n: Math.ceil(n / CELLS_PER_SHEET) });
  const counts = (books: number, rows: number) => {
    const b = t('labels.counts.books', { count: books, n: num(books) });
    const r = t('labels.counts.rows', { count: rows, n: num(rows) });
    const items = books === 0 ? r : rows === 0 ? b : t('labels.header.and', { a: b, b: r });
    return t('labels.firstUse.counts', { books: items, sheets: sheets(books + rows) });
  };

  const restBooks = rest.reduce((n, u) => n + u.books, 0);
  const restRows = rest.reduce((n, u) => n + u.rows, 0);
  const rooms = [...new Set(rest.map((u) => u.room).filter((r): r is string => !!r))].join(', ');

  return (
    <section className={styles.firstUse} aria-labelledby="labels-first-use">
      <h2 id="labels-first-use" className={styles.firstTitle}>
        {t('labels.firstUse.title')}
      </h2>
      <p className={styles.firstText}>{t('labels.firstUse.text')}</p>
      <div className={styles.units} role="group" aria-label={t('labels.firstUse.list')}>
        {named.map((u) => {
          const rowCount = shelves?.find((s) => s.id === u.shelfId)?.rows;
          const meta = [u.room, rowCount === undefined ? null : t('labels.counts.rows', { count: rowCount, n: rowCount })].filter(Boolean);
          return (
            <button
              key={u.shelfId}
              type="button"
              aria-pressed={selected === u.shelfId}
              className={cx(styles.unit, selected === u.shelfId && styles.unitOn)}
              onClick={() => onPick(selected === u.shelfId ? null : u.shelfId)}
            >
              <span className={styles.unitName}>{u.name}</span>
              <span className={styles.unitMeta}>{meta.join(' · ')}</span>
              <span className={styles.unitCounts}>{counts(u.books, u.rows)}</span>
            </button>
          );
        })}
        {rest.length > 0 ? (
          <button type="button" className={styles.unit} onClick={() => setAll(true)}>
            <span className={styles.unitName}>{t('labels.firstUse.others', { count: rest.length })}</span>
            <span className={styles.unitMeta}>{rooms}</span>
            <span className={styles.unitCounts}>{counts(restBooks, restRows)}</span>
          </button>
        ) : null}
      </div>
    </section>
  );
}
