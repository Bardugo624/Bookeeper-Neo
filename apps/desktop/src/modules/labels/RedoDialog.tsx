import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import type { LabelBatch, LabelBatchItem } from '@bookeeper/api';
import { Button, IconButton } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useT, type Translate } from '../../app';
import { apiErrorMessage } from '../../kit';
import { useClient } from '../../session';
import { useLabelsDevice } from './labelsDevice';
import { DrawSuperseded, renderPdfPage } from './pdfPreview';
import { SheetGrid } from './SheetGrid';
import { FORMATS } from './sheetMath';
import { useBatches } from './useBatches';
import { useLabelsKey } from './useLabelsQueue';
import styles from './RedoDialog.module.css';

/** Entries of «Da rifare» drawn at once: a long list opens the rest on request, so the dialog stays quick. */
export const LIST_LIMIT = 100;

function itemTitle(item: LabelBatchItem, t: Translate): string {
  if (item.kind === 'book') return item.title ?? '';
  if (item.kind === 'row') return t('labels.row.title', { name: item.shelf_name ?? '', row: item.shelf_row ?? 0 });
  return item.shelf_name ?? '';
}

interface RowProps {
  title: string;
  where: string;
  removeLabel: string;
  pos: number;
  onRemove(pos: number): void;
}

const Row = memo(function Row({ title, where, removeLabel, pos, onRemove }: RowProps) {
  return (
    <li className={styles.row}>
      <span className={styles.rowTitle}>{title}</span>
      <span className={styles.rowWhere}>{where}</span>
      <IconButton icon="close" size="sm" label={removeLabel} onClick={() => onRemove(pos)} />
    </li>
  );
});

export interface RedoDialogProps {
  batch: LabelBatch;
  onClose: () => void;
  /** The answer was recorded. */
  onAnswered: () => void;
}

/** «Quali sono da rifare?»: the PDF of the batch drawn, the cells over it to touch the labels that came out badly. */
export function RedoDialog({ batch, onClose, onAnswered }: RedoDialogProps) {
  const t = useT();
  const client = useClient();
  const key = useLabelsKey();
  const batches = useBatches();
  const { offset } = useLabelsDevice();
  const format = batch.format;
  const per = FORMATS[format].perSheet;
  const sheets = Math.max(1, batch.sheets);

  const [page, setPage] = useState(0);
  const [redo, setRedo] = useState<ReadonlySet<number>>(new Set());
  const [notOut, setNotOut] = useState<ReadonlySet<number>>(new Set());
  const [showAll, setShowAll] = useState(false);
  const [busy, setBusy] = useState(false);
  const [drawProblem, setDrawProblem] = useState<unknown>(null);
  const canvas = useRef<HTMLCanvasElement>(null);

  const itemsQuery = useQuery({
    queryKey: [...key, 'batch-items', batch.id],
    retry: false,
    queryFn: async () => (await client.labelBatchItems(batch.id)).items,
  });
  const pdfQuery = useQuery({
    queryKey: [...key, 'batch-pdf', batch.id, offset.x, offset.y],
    retry: false,
    staleTime: Infinity,
    gcTime: 0,
    queryFn: () => client.labelBatchPdf(batch.id, offset),
  });
  const items = useMemo(() => itemsQuery.data ?? [], [itemsQuery.data]);
  const pdf = pdfQuery.data;

  useEffect(() => {
    const target = canvas.current;
    if (!pdf || !target) return;
    let live = true;
    renderPdfPage(pdf, page, target)
      .then(() => live && setDrawProblem(null))
      .catch((error: unknown) => {
        if (live && !(error instanceof DrawSuperseded)) setDrawProblem(error);
      });
    return () => {
      live = false;
    };
  }, [pdf, page]);

  const byPos = useMemo(() => new Map(items.map((i) => [i.pos, i])), [items]);
  const onPage = useMemo(() => {
    const out = new Map<number, LabelBatchItem>();
    for (const i of items) if (i.page === page) out.set(i.cell, i);
    return out;
  }, [items, page]);
  const pageItems = useMemo(() => items.filter((i) => i.page === page), [items, page]);

  // What counts: a mark on a sheet that did not come out is ignored, as the server does.
  const effective = useMemo(() => [...redo].filter((p) => {
    const it = byPos.get(p);
    return it !== undefined && !notOut.has(it.page);
  }).sort((a, b) => a - b), [redo, notOut, byPos]);
  const outCount = useMemo(() => items.filter((i) => notOut.has(i.page)).length, [items, notOut]);
  const good = items.length - outCount - effective.length;

  const toggle = useCallback((pos: number) => {
    setRedo((prev) => {
      const next = new Set(prev);
      if (!next.delete(pos)) next.add(pos);
      return next;
    });
  }, []);
  const remove = useCallback((pos: number) => {
    setRedo((prev) => {
      const next = new Set(prev);
      next.delete(pos);
      return next;
    });
  }, []);

  const pageOut = notOut.has(page);
  const allOnPage = pageItems.length > 0 && pageItems.every((i) => redo.has(i.pos));
  const wholeSheet = () =>
    setRedo((prev) => {
      const next = new Set(prev);
      for (const i of pageItems) if (allOnPage) next.delete(i.pos);
      else next.add(i.pos);
      return next;
    });
  const sheetNotOut = () =>
    setNotOut((prev) => {
      const next = new Set(prev);
      if (!next.delete(page)) next.add(page);
      return next;
    });

  const cellState = (n: number) => {
    const item = onPage.get(n);
    if (!item) {
      const before = page === 0 && n < batch.first_cell;
      return { name: t('labels.redo.cell.empty', { n }), state: before ? ('used' as const) : ('free' as const), disabled: true };
    }
    const marked = redo.has(item.pos) && !pageOut;
    return {
      name: t('labels.redo.cell.label', { n, title: itemTitle(item, t) }),
      state: marked ? ('redo' as const) : ('free' as const),
      pressed: marked,
      disabled: pageOut,
    };
  };

  // The next print: after the last cell of the last sheet that came out.
  const lastOut = (() => {
    for (let p = sheets - 1; p >= 0; p--) if (!notOut.has(p)) return p;
    return null;
  })();
  let next: string;
  if (lastOut === null) next = t('labels.redo.next.none');
  else {
    const lastCell = lastOut === sheets - 1 ? batch.last_cell : per;
    if (lastCell >= per) next = t('labels.redo.next.newSheet');
    else next = t(lastOut === 0 ? 'labels.redo.next.started' : 'labels.redo.next.fresh', { n: lastCell + 1 });
  }

  const submit = async () => {
    setBusy(true);
    const done = await batches.answer(batch, { redo: effective, notOut: [...notOut].sort((a, b) => a - b) });
    setBusy(false);
    if (done) {
      onClose();
      onAnswered();
    }
  };

  const marked = effective.length + outCount > 0;
  const confirmLabel =
    good <= 0
      ? t('labels.redo.noneGood')
      : !marked
        ? t('labels.redo.confirmAll')
        : t('labels.redo.confirm', { count: good, n: good });
  const shown = showAll ? effective : effective.slice(0, LIST_LIMIT);
  const where = (i: LabelBatchItem) =>
    sheets > 1 ? t('labels.redo.whereSheet', { p: i.page + 1, n: i.cell }) : t('labels.redo.where', { n: i.cell });
  const problem = itemsQuery.error ?? pdfQuery.error ?? drawProblem;

  return (
    <Dialog
      open
      onOpenChange={(open) => {
        if (!open && !busy) onClose();
      }}
      title={t('labels.redo.title')}
      description={t('labels.redo.text')}
      closeLabel={t('common.close')}
      size="xl"
    >
      <div className={styles.root}>
        <div className={styles.sheetCol}>
          <div className={styles.sheet} data-out={pageOut || undefined}>
            <canvas ref={canvas} className={styles.canvas} role="img" aria-label={t('labels.preview.alt', { n: page + 1, total: sheets })} />
            {!pdf && !problem ? (
              <p role="status" className={styles.loading}>
                {t('labels.redo.loading')}
              </p>
            ) : null}
            <SheetGrid format={format} offset={offset} label={t('labels.redo.grid')} cell={cellState} onChoose={(n) => {
              const item = onPage.get(n);
              if (item) toggle(item.pos);
            }} />
          </div>
        </div>

        <div className={styles.side}>
          {sheets > 1 ? (
            <div className={styles.pager}>
              <IconButton icon="chevron-left" size="sm" label={t('labels.preview.prev')} disabled={page === 0} onClick={() => setPage(page - 1)} />
              <span>{t('labels.preview.sheetOf', { n: page + 1, total: sheets })}</span>
              <IconButton icon="chevron-right" size="sm" label={t('labels.preview.next')} disabled={page >= sheets - 1} onClick={() => setPage(page + 1)} />
            </div>
          ) : null}

          <section className={styles.listBlock} aria-labelledby="redo-list-title">
            <h3 id="redo-list-title" className={styles.caption}>
              {t('labels.redo.list', { n: effective.length })}
            </h3>
            {effective.length === 0 ? (
              <p className={styles.hint}>{t('labels.redo.none')}</p>
            ) : (
              <>
                <ul className={styles.list}>
                  {shown.map((pos) => {
                    const item = byPos.get(pos)!;
                    const title = itemTitle(item, t);
                    return <Row key={pos} pos={pos} title={title} where={where(item)} removeLabel={t('labels.redo.remove', { title })} onRemove={remove} />;
                  })}
                </ul>
                {effective.length > shown.length ? (
                  <Button variant="ghost" size="sm" onClick={() => setShowAll(true)}>
                    {t('labels.redo.more', { n: effective.length - shown.length })}
                  </Button>
                ) : null}
              </>
            )}
            {[...notOut].sort((a, b) => a - b).map((p) => (
              <p key={p} className={styles.out}>
                {t('labels.redo.outNote', { p: p + 1 })}
              </p>
            ))}
          </section>

          <div className={styles.links}>
            <Button variant="ghost" size="sm" disabled={pageOut || pageItems.length === 0} onClick={wholeSheet}>
              {allOnPage ? t('labels.redo.wholeSheetClear') : t('labels.redo.wholeSheet')}
            </Button>
            <Button variant="ghost" size="sm" onClick={sheetNotOut}>
              {pageOut ? t('labels.redo.sheetOut') : t('labels.redo.sheetNotOut')}
            </Button>
          </div>

          {problem ? (
            <div role="alert" className={styles.error}>
              <span>{apiErrorMessage(t, problem)}</span>
              <Button variant="ghost" size="sm" onClick={() => { void itemsQuery.refetch(); void pdfQuery.refetch(); setDrawProblem(null); }}>
                {t('common.retry')}
              </Button>
            </div>
          ) : null}

          <p className={styles.note}>{next}</p>

          <div className={styles.actions}>
            <Button variant="secondary" disabled={busy} onClick={onClose}>
              {t('labels.redo.back')}
            </Button>
            <Button variant="primary" loading={busy} loadingLabel={t('labels.redo.saving')} disabled={itemsQuery.isPending || items.length === 0} onClick={() => void submit()}>
              {confirmLabel}
            </Button>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
