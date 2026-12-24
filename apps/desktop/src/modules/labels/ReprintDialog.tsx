import { useId, useMemo, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { ShelfOut } from '@bookeeper/api';
import { Button } from '@bookeeper/ui/base';
import { Dialog, Select } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { cx } from '../../kit/cx';
import { useClient } from '../../session';
import { useLabelsDevice } from './labelsDevice';
import { FORMATS } from './sheetMath';
import { useLabelsKey } from './useLabelsQueue';
import styles from './ReprintDialog.module.css';

/** The most labels one print can hold: `POST /labels/entries` and `/labels/batches` stop here. */
export const MAX_LABELS = 2000;

/** What the dialog asks the page to open. */
export interface ReprintChoice {
  shelfId: string;
  /** Rows counted from 1, ascending; `null` is every row. */
  rows: number[] | null;
  books: boolean;
  rowLabels: boolean;
  shelfLabel: boolean;
}

export interface ReprintDialogProps {
  /** The cabinets of the library, in the order the select lists them. */
  shelves: ShelfOut[];
  /** The cabinet chosen when the dialog opens. */
  initial: string;
  onClose(): void;
  onContinue(choice: ReprintChoice): void;
}

interface Counts {
  books: number;
  rows: number;
  shelf: number;
}

/** `POST /labels/entries` for the cabinet and rows chosen: one read gives the three numbers. */
function useCounts(shelfId: string, rows: number[] | null) {
  const client = useClient();
  const key = useLabelsKey();
  return useQuery({
    queryKey: [...key, 'reprint-counts', shelfId, rows],
    retry: false,
    gcTime: 0,
    queryFn: async (): Promise<Counts> => {
      const { entries } = await client.labelEntries({ shelf: { shelf_id: shelfId, rows, books: true, row_labels: true, shelf_label: true } });
      const count = (kind: string) => entries.filter((e) => e.kind === kind).length;
      return { books: count('book'), rows: count('row'), shelf: count('shelf') };
    },
  });
}

/** «Ristampa un mobile»: the cabinet, its rows, what to print, and how many sheets it takes. */
export function ReprintDialog({ shelves, initial, onClose, onContinue }: ReprintDialogProps) {
  const t = useT();
  const locale = useLocale();
  const { format } = useLabelsDevice();
  const ids = useId();
  const [shelfId, setShelfId] = useState(shelves.some((s) => s.id === initial) ? initial : (shelves[0]?.id ?? ''));
  const [picked, setPicked] = useState<ReadonlySet<number>>(new Set());
  const [books, setBooks] = useState(true);
  const [rowLabels, setRowLabels] = useState(true);
  const [shelfLabel, setShelfLabel] = useState(false);
  const shelf = shelves.find((s) => s.id === shelfId);
  const rowCount = shelf?.rows ?? 0;
  // Every row ticked one by one is the same as «Tutti».
  const rows = useMemo(() => (picked.size === 0 || picked.size === rowCount ? null : [...picked].filter((n) => n <= rowCount).sort((a, b) => a - b)), [picked, rowCount]);
  const counts = useCounts(shelfId, rows);
  const num = (n: number) => n.toLocaleString(locale);

  const data = counts.data;
  const total = data ? (books ? data.books : 0) + (rowLabels ? data.rows : 0) + (shelfLabel ? data.shelf : 0) : null;
  const sheets = total === null ? 0 : Math.ceil(total / FORMATS[format].perSheet);
  const tooMany = total !== null && total > MAX_LABELS;
  const nothing = total === 0;
  const ready = total !== null && total > 0 && !tooMany;

  const toggleRow = (n: number) =>
    setPicked((prev) => {
      const next = new Set(prev);
      if (!next.delete(n)) next.add(n);
      return next;
    });
  const field = (id: string, label: string, on: boolean, set: (v: boolean) => void, count: number | null, extra?: string) => (
    <label className={styles.what}>
      <input type="checkbox" className={styles.box} checked={on} onChange={(e) => set(e.target.checked)} aria-labelledby={`${ids}-${id}-name`} aria-describedby={`${ids}-${id}`} />
      <span id={`${ids}-${id}-name`} className={styles.whatName}>{label}</span>
      <span id={`${ids}-${id}`} className={styles.whatCount}>
        {count === null ? '…' : extra ? `${num(count)} · ${extra}` : num(count)}
      </span>
    </label>
  );

  let status: string;
  if (counts.isError) status = '';
  else if (total === null) status = t('labels.reprint.counting');
  else status = `${t('labels.header.picked', { count: total, n: num(total) })}, ${t('labels.counts.sheets', { count: sheets, n: num(sheets) })}`;
  const note = tooMany
    ? t('labels.reprint.tooMany', { max: num(MAX_LABELS) })
    : nothing
      ? t(!books && !rowLabels && !shelfLabel ? 'labels.reprint.nothingTicked' : 'labels.reprint.nothing')
      : null;

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
      title={t('labels.reprint.title')}
      description={t('labels.reprint.description')}
      closeLabel={t('common.close')}
      footer={
        <div className={styles.footer}>
          <span className={styles.total} role="status" data-testid="reprint-total">
            {status}
          </span>
          <Button variant="secondary" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button
            variant="primary"
            disabled={!ready}
            onClick={() => onContinue({ shelfId, rows, books, rowLabels, shelfLabel })}
          >
            {t('labels.reprint.continue')}
          </Button>
        </div>
      }
    >
      <div className={styles.body}>
        <div className={styles.block}>
          <span className={styles.caption} id={`${ids}-cabinet`}>
            {t('labels.reprint.cabinet')}
          </span>
          <Select
            aria-label={t('labels.reprint.cabinet')}
            options={shelves.map((s) => ({ value: s.id, label: `${s.label_code} · ${s.name}` }))}
            value={shelfId}
            onValueChange={(v) => {
              setShelfId(v);
              setPicked(new Set());
            }}
          />
        </div>
        <div className={styles.block} role="group" aria-labelledby={`${ids}-rows`}>
          <span className={styles.caption} id={`${ids}-rows`}>
            {t('labels.reprint.rows')}
          </span>
          <div className={styles.chips}>
            <button type="button" className={cx(styles.chip, styles.chipAll)} aria-pressed={picked.size === 0} onClick={() => setPicked(new Set())}>
              {t('labels.filter.all')}
            </button>
            {Array.from({ length: rowCount }, (_, i) => i + 1).map((n) => (
              <button
                key={n}
                type="button"
                className={styles.chip}
                aria-pressed={picked.has(n)}
                aria-label={t('labels.reprint.row', { n })}
                onClick={() => toggleRow(n)}
              >
                {n}
              </button>
            ))}
          </div>
        </div>
        <div className={styles.block} role="group" aria-labelledby={`${ids}-what`}>
          <span className={styles.caption} id={`${ids}-what`}>
            {t('labels.reprint.what')}
          </span>
          <div className={styles.whats}>
            {field('books', t('labels.reprint.books'), books, setBooks, data?.books ?? null)}
            {field('rows', t('labels.reprint.rowLabels'), rowLabels, setRowLabels, data?.rows ?? null)}
            {field('shelf', t('labels.reprint.shelf'), shelfLabel, setShelfLabel, data?.shelf ?? null, t('labels.reprint.shelfHint'))}
          </div>
        </div>
        {counts.isError ? (
          <div role="alert" className={styles.note}>
            <span>{apiErrorMessage(t, counts.error)}</span>
            <Button variant="ghost" size="sm" onClick={() => void counts.refetch()}>
              {t('common.retry')}
            </Button>
          </div>
        ) : note ? (
          <p role="alert" className={styles.note}>
            {note}
          </p>
        ) : null}
      </div>
    </Dialog>
  );
}
