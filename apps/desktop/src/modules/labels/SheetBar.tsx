import { useEffect, useRef } from 'react';
import type { LabelBatch, SheetItem } from '@bookeeper/api';
import { Button, Icon } from '@bookeeper/ui/base';
import { Select } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { useLabelsDevice } from './labelsDevice';
import { PendingQuestion } from './PendingQuestion';
import { SheetPopover } from './SheetPopover';
import { FORMATS, FORMAT_IDS, meterWords, sheetPlan, type FormatId } from './sheetMath';
import { useLabelSheets } from './useLabelSheets';
import styles from './SheetBar.module.css';

export interface SheetBarProps {
  /** The ticked entries, in page order. */
  items: SheetItem[];
  onPreview: () => void;
  /** The batch waiting for its answer: the bar asks «Le hai stampate?» instead of measuring the sheet. */
  pending?: LabelBatch | null;
  /** «Non ancora» was said on this computer for the pending batch: only a line remains, above the meter. */
  later?: boolean;
  /** Why the save of the pending PDF failed, if it did. */
  error?: unknown;
  focusToken?: number;
  /** The question took the focus asked for with `focusToken`. */
  onFocused?: () => void;
  onLater?: () => void;
  /** «Rispondi»: the line gives way to the question. */
  onReply?: () => void;
  onAnswered?: () => void;
}

export function SheetBar({ items, onPreview, pending = null, later = false, error = null, focusToken = 0, onFocused, onLater, onReply, onAnswered }: SheetBarProps) {
  const t = useT();
  const locale = useLocale();
  const asking = pending !== null && !later;
  // «Non ancora» leaves with its question: the focus goes to «Rispondi», which brings it back.
  const reply = useRef<HTMLButtonElement>(null);
  const putOff = useRef(false);
  useEffect(() => {
    if (asking || !putOff.current) return;
    putOff.current = false;
    reply.current?.focus({ preventScroll: true });
  }, [asking]);
  return (
    <div className={styles.foot}>
      <div className={styles.bar}>
        {pending && asking ? (
          <PendingQuestion batch={pending} error={error} focusToken={focusToken} onFocused={() => onFocused?.()} onLater={() => {
              putOff.current = true;
              onLater?.();
            }} onAnswered={() => onAnswered?.()} />
        ) : (
          <>
            {pending ? (
              <p className={styles.waiting} data-testid="pending-line">
                <Icon name="file" size={16} />
                <span>
                  {t('labels.later.text', { count: pending.count, n: pending.count.toLocaleString(locale) })}
                  {' · '}
                </span>
                <button ref={reply} type="button" className={styles.reply} onClick={() => onReply?.()}>
                  {t('labels.later.reply')}
                </button>
              </p>
            ) : null}
            <div className={styles.row}>
              <Gauge count={items.length} reopen={pending !== null} onPreview={onPreview} />
            </div>
          </>
        )}
      </div>
    </div>
  );
}

function Gauge({ count, reopen, onPreview }: { count: number; reopen: boolean; onPreview: () => void }) {
  const t = useT();
  const locale = useLocale();
  const { format, setFormat } = useLabelsDevice();
  const { sheet, error: sheetError, oldServer } = useLabelSheets();
  const nextCell = sheet.next_cell;
  const num = (n: number) => n.toLocaleString(locale);
  const plan = sheetPlan(format, nextCell, count);
  const per = FORMATS[format].perSheet;
  const multi = plan.sheets > 1;
  // The gauge shows the last sheet: before the print only on a single sheet.
  const before = multi ? 0 : plan.used;
  const mine = multi ? plan.lastSheetCells : count;
  const pct = (n: number) => `${(n / per) * 100}%`;

  const options = FORMAT_IDS.map((id) => ({
    value: id,
    label: t('labels.bar.option', { name: t(`labels.bar.formats.${id}`), w: FORMATS[id].w, h: FORMATS[id].h, per: FORMATS[id].perSheet }),
  }));

  const cells = t('labels.bar.cells', { n: num(plan.lastSheetCells), total: num(per) });
  const words = meterWords(format, nextCell, count);
  const lead = t(words.key, { ...words.values, n: num(words.values.n ?? 0) });

  return (
    <>
      <div className={styles.format}>
        <span className={styles.caption}>{t('labels.bar.format')}</span>
        <Select aria-label={t('labels.bar.format')} options={options} value={format} onValueChange={(v) => setFormat(v as FormatId)} />
      </div>
      <div className={styles.gauge}>
        <div className={styles.line}>
          <span className={styles.lead}>{lead}</span>
          <span className={styles.cellsGroup}>
            <span className={styles.cells}>{multi ? t('labels.bar.lastSheet', { n: num(plan.lastSheetCells), total: num(per) }) : cells}</span>
            <SheetPopover />
          </span>
        </div>
        <div
          className={styles.meter}
          role="meter"
          aria-label={t('labels.bar.meter')}
          aria-valuemin={0}
          aria-valuemax={per}
          aria-valuenow={plan.lastSheetCells}
          aria-valuetext={cells}
        >
          <span className={styles.used} style={{ width: pct(before) }} data-testid="seg-used" />
          <span className={styles.mine} style={{ width: pct(mine) }} data-testid="seg-mine" />
          <span className={styles.free} style={{ width: pct(per - before - mine) }} data-testid="seg-free" />
        </div>
        {sheetError && !oldServer ? (
          <p role="alert" className={styles.sheetError}>
            {apiErrorMessage(t, sheetError)}
          </p>
        ) : null}
        <div className={styles.line}>
          <ul className={styles.legend}>
            <li>
              <i className={`${styles.key} ${styles.keyUsed}`} aria-hidden="true" />
              {t('labels.bar.legend.used')}
            </li>
            <li>
              <i className={`${styles.key} ${styles.keyMine}`} aria-hidden="true" />
              {t('labels.bar.legend.mine')}
            </li>
            <li>
              <i className={`${styles.key} ${styles.keyFree}`} aria-hidden="true" />
              {t('labels.bar.legend.free')}
            </li>
          </ul>
          <span className={styles.missing}>{plan.free === 0 ? t('labels.bar.full') : t('labels.bar.missing', { n: num(plan.free) })}</span>
        </div>
      </div>
      <div className={styles.preview}>
        <Button variant="primary" icon="printer" disabled={count === 0 && !reopen} onClick={onPreview}>
          {t('labels.bar.preview')}
        </Button>
      </div>
    </>
  );
}
