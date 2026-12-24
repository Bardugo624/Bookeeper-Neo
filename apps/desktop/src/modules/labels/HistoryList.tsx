import { useRef } from 'react';
import type { LabelBatch } from '@bookeeper/api';
import { Button, EmptyState, IconButton, Skeleton } from '@bookeeper/ui/base';
import { Menu } from '@bookeeper/ui/overlays';
import { useLocale, useT, type Translate } from '../../app';
import { ErrorState } from '../../kit';
import { FORMATS } from './sheetMath';
import { useBatches } from './useBatches';
import styles from './HistoryList.module.css';

/** «Ieri alle 18:40», «Oggi alle 18:40», «14 novembre» (with the year when it is not this one). */
function when(t: Translate, locale: string, at: number): string {
  const date = new Date(at * 1000);
  const now = new Date();
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(date)) / 86_400_000);
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(date);
  if (days === 0) return t('labels.history.when.today', { time });
  if (days === 1) return t('labels.history.when.yesterday', { time });
  const opts: Intl.DateTimeFormatOptions = { day: 'numeric', month: 'long', ...(date.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) };
  return t('labels.history.when.on', { date: new Intl.DateTimeFormat(locale, opts).format(date) });
}

/** «63 etichette · 2 da rifare», «6 etichette di ripiano», «148 etichette, Libreria grande». */
function countText(t: Translate, num: (n: number) => string, b: LabelBatch): string {
  const key = b.books === 0 && b.shelves === 0 && b.rows > 0 ? 'countRows' : b.books === 0 && b.rows === 0 && b.shelves > 0 ? 'countShelves' : 'count';
  let text = t(`labels.history.${key}`, { count: b.count, n: num(b.count) });
  if (b.shelf_name) text = t('labels.history.inCabinet', { what: text, name: b.shelf_name });
  if (b.redo > 0) text = `${text} · ${t('labels.history.redo', { n: num(b.redo) })}`;
  return text;
}

/** «50–65, poi 1–4 · Dorso», «1–63 · Dorso», «3 fogli · Dorso». */
function cellsText(t: Translate, num: (n: number) => string, b: LabelBatch): string {
  const per = FORMATS[b.format].perSheet;
  let cells: string;
  if (b.sheets <= 1) {
    cells = b.last_cell <= b.first_cell ? t('labels.history.cells.single', { n: num(b.first_cell) }) : t('labels.history.cells.range', { from: num(b.first_cell), to: num(b.last_cell) });
  } else if (b.sheets === 2) {
    cells = t('labels.history.cells.then', { from: num(b.first_cell), to: num(per), last: num(b.last_cell) });
  } else {
    cells = t('labels.history.cells.sheets', { count: b.sheets, n: num(b.sheets) });
  }
  return t('labels.history.withFormat', { cells, format: t(`labels.bar.formats.${b.format}`) });
}

export interface HistoryListProps {
  /** «Rispondi»: the page goes back to the queue, with the question open. */
  onReply(): void;
  /** «Ristampa questo lotto»: the page opens the queue with those labels alone. */
  onReprint(batch: LabelBatch): void;
}

/** «Stampe fatte»: the PDFs made, the one waiting for its answer first. */
export function HistoryList({ onReply, onReprint }: HistoryListProps) {
  const t = useT();
  const locale = useLocale();
  const batches = useBatches();
  const num = (n: number) => n.toLocaleString(locale);
  const busy = useRef(false);

  if (batches.error) return <ErrorState error={batches.error} onRetry={batches.retry} />;
  if (batches.loading) {
    return (
      <div role="status" className={styles.skeletons}>
        <span className={styles.srOnly}>{t('labels.history.loading')}</span>
        {[0, 1, 2].map((i) => (
          <Skeleton key={i} height={64} />
        ))}
      </div>
    );
  }
  if (batches.batches.length === 0) {
    return <EmptyState icon="tags" title={t('labels.history.empty.title')} text={t('labels.history.empty.text')} />;
  }

  const open = async (b: LabelBatch) => {
    if (busy.current) return;
    busy.current = true;
    try {
      await batches.openPdf(b);
    } finally {
      busy.current = false;
    }
  };
  // The waiting batch leads; the rest keep the server's order (newest first).
  const ordered = [...batches.batches].sort((a, b) => Number(b.status === 'pending') - Number(a.status === 'pending'));

  return (
    <>
      <ul className={styles.list} aria-label={t('labels.tabs.history')}>
        {ordered.map((b) => {
          const waiting = b.status === 'pending';
          const at = when(t, locale, b.created_at);
          return (
            <li key={b.id} className={styles.row} data-testid="history-row" data-pending={waiting ? 'true' : undefined}>
              <span className={styles.who}>
                <span className={styles.when}>{at}</span>
                {b.created_by ? <span className={styles.by}>{b.created_by}</span> : null}
              </span>
              <span className={styles.count}>{countText(t, num, b)}</span>
              <span className={styles.cells}>{cellsText(t, num, b)}</span>
              <span className={styles.actions}>
                {waiting ? (
                  <>
                    <Button variant="primary" onClick={onReply}>
                      {t('labels.history.reply')}
                    </Button>
                    <Menu
                      trigger={<IconButton icon="more" size="sm" label={t('labels.history.more', { when: at })} />}
                      items={[{ id: 'pdf', label: t('labels.history.openPdf'), onSelect: () => void open(b) }]}
                    />
                  </>
                ) : (
                  <>
                    <Button variant="secondary" onClick={() => onReprint(b)}>
                      {t('labels.history.reprint')}
                    </Button>
                    <Menu
                      trigger={<IconButton icon="more" size="sm" label={t('labels.history.more', { when: at })} />}
                      items={[
                        { id: 'pdf', label: t('labels.history.openPdf'), onSelect: () => void open(b) },
                        ...(b.can_undo ? [{ id: 'undo', label: t('labels.history.undo'), onSelect: () => void batches.undo(b.id) }] : []),
                      ]}
                    />
                  </>
                )}
              </span>
            </li>
          );
        })}
      </ul>
      <p className={styles.note}>{t('labels.history.note')}</p>
    </>
  );
}
