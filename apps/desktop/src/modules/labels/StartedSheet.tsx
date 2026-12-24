import { useLocale, useT } from '../../app';
import { useLabelsDevice } from './labelsDevice';
import { FORMATS } from './sheetMath';
import { useLabelSheets } from './useLabelSheets';
import styles from './StartedSheet.module.css';

/** Columns of each format's sheet, as the preview lays it out. */
const COLS = { dorso: 5, striscia: 4, grande: 4 } as const;

/** The empty queue's note about the sheet already started (the library's, shared): a miniature grid and what is left on it. */
export function StartedSheet() {
  const t = useT();
  const locale = useLocale();
  const { format } = useLabelsDevice();
  const nextCell = useLabelSheets().sheet.next_cell;
  if (nextCell <= 1) return null;
  const info = FORMATS[format];
  const left = info.perSheet - nextCell + 1;
  const name = t('labels.started.format', { name: t(`labels.bar.formats.${format}`), w: info.w, h: info.h });
  return (
    <div className={styles.sheet} data-testid="started-sheet">
      <div
        className={styles.grid}
        role="img"
        aria-label={t('labels.started.alt')}
        style={{ gridTemplateColumns: `repeat(${COLS[format]}, 1fr)` }}
      >
        {Array.from({ length: info.perSheet }, (_, i) => (
          <span key={i} className={i < nextCell - 1 ? styles.used : styles.free} />
        ))}
      </div>
      <p className={styles.text}>
        {t('labels.started.line', { count: left, format: name, n: left.toLocaleString(locale), m: nextCell.toLocaleString(locale) })}
      </p>
    </div>
  );
}
