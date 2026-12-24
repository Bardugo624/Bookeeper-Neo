import { useMutation, useQueryClient } from '@tanstack/react-query';
import type { SheetItem } from '@bookeeper/api';
import { Button, Icon } from '@bookeeper/ui/base';
import { Select, useToast } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { useClient } from '../../session';
import { useLabelsDevice } from './labelsDevice';
import { SheetPopover } from './SheetPopover';
import { FORMATS, FORMAT_IDS, advanceNextCell, meterWords, sheetPlan, type FormatId } from './sheetMath';
import { useLabelSheets } from './useLabelSheets';
import { useLabelsKey } from './useLabelsQueue';
import styles from './SheetBar.module.css';

/** What a save of the PDF leaves behind: the bar then asks «Le hai stampate?». */
export interface SavedSheet {
  fileName: string;
  count: number;
  firstCell: number;
  items: SheetItem[];
}

export interface SheetBarProps {
  /** The ticked entries, in page order. */
  items: SheetItem[];
  onPreview: () => void;
  saved?: SavedSheet | null;
  /** The question is answered («Sì» recorded, or «Non ancora»). */
  onSavedDone?: () => void;
}

export function SheetBar({ items, onPreview, saved = null, onSavedDone }: SheetBarProps) {
  return (
    <div className={styles.foot}>
      <div className={styles.bar}>
        {saved ? (
          <div className={styles.asked}>
            <Asked saved={saved} onDone={() => onSavedDone?.()} />
          </div>
        ) : (
          <div className={styles.row}>
            <Gauge count={items.length} onPreview={onPreview} />
          </div>
        )}
      </div>
    </div>
  );
}

function Gauge({ count, onPreview }: { count: number; onPreview: () => void }) {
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
        <Button variant="primary" icon="printer" disabled={count === 0} onClick={onPreview}>
          {t('labels.bar.preview')}
        </Button>
      </div>
    </>
  );
}

function Asked({ saved, onDone }: { saved: SavedSheet; onDone: () => void }) {
  const t = useT();
  const client = useClient();
  const queryClient = useQueryClient();
  const key = useLabelsKey();
  const toast = useToast();
  const { format } = useLabelsDevice();
  const { setNextCell } = useLabelSheets();
  const plan = sheetPlan(format, saved.firstCell, saved.count);

  const printed = useMutation({
    mutationFn: () => {
      const books: string[] = [];
      const rows: { label_code: number; row: number }[] = [];
      for (const it of saved.items) {
        if ('book' in it && it.book) books.push(it.book);
        else if ('row' in it && it.row) rows.push({ label_code: it.row.label_code, row: it.row.row });
      }
      return client.labelsPrinted({ books, rows });
    },
    onSuccess: async () => {
      setNextCell(advanceNextCell(format, saved.firstCell, saved.count), format);
      toast.show({ title: t('labels.bar.removed', { count: saved.items.length, n: saved.items.length }), tone: 'ok' });
      await queryClient.invalidateQueries({ queryKey: key });
      onDone();
    },
    onError: (error) => toast.show({ title: apiErrorMessage(t, error), tone: 'danger' }),
  });

  return (
    <>
      <span className={styles.fileTile} aria-hidden="true" data-testid="file-tile">
        <Icon name="file" size={20} />
      </span>
      <div className={styles.ask}>
        <p className={styles.question}>{t('labels.bar.asked')}</p>
        <p className={styles.saved}>
          {t('labels.bar.savedAs', { count: saved.count, file: saved.fileName, n: saved.count, from: plan.from, to: plan.to })}
        </p>
      </div>
      <div className={styles.answers}>
        <Button variant="secondary" disabled={printed.isPending} onClick={onDone}>
          {t('labels.bar.notYet')}
        </Button>
        <Button variant="primary" icon="check" loading={printed.isPending} loadingLabel={t('labels.bar.saving')} onClick={() => printed.mutate()}>
          {t('labels.bar.yes')}
        </Button>
      </div>
    </>
  );
}
