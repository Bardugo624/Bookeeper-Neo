import { useEffect, useMemo, useRef, useState } from 'react';
import { useMutation, useQueryClient } from '@tanstack/react-query';
import type { SheetItem } from '@bookeeper/api';
import { Button, IconButton } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient } from '../../session';
import { Stepper } from './CalibrateDialog';
import { useLabelsDevice } from './labelsDevice';
import { useLabelSheets } from './useLabelSheets';
import { isPendingConflict } from './useBatches';
import { useLabelsKey } from './useLabelsQueue';
import { DrawSuperseded, renderPdfPage } from './pdfPreview';
import { SheetGrid } from './SheetGrid';
import { FORMATS, meterWords, sheetPlan } from './sheetMath';
import styles from './PreviewDialog.module.css';

function fileName(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `etichette-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}.pdf`;
}

export interface PreviewDialogProps {
  /** The ticked entries, in page order. */
  items: SheetItem[];
  onClose: () => void;
  /**
   * A batch is waiting for its answer: the PDF was saved, or the save failed after the batch was made (`error`), or
   * another batch was already waiting. The dialog closes itself right after; the page shows the question.
   */
  onPending: (result: { error?: unknown }) => void;
  /** The «calibra la stampante» link of the note. */
  onCalibrate: () => void;
}

/** «Anteprima»: the real sheet drawn by pdf.js, the cells to pick the first free one, and «Crea il PDF». */
export function PreviewDialog({ items, onClose, onPending, onCalibrate }: PreviewDialogProps) {
  const t = useT();
  const locale = useLocale();
  const client = useClient();
  const platform = usePlatform();
  const { format, offset } = useLabelsDevice();
  const labelSheets = useLabelSheets();
  const per = FORMATS[format].perSheet;
  const lang = locale === 'en' ? 'en' : 'it';
  const num = (n: number) => n.toLocaleString(locale);

  // The first cell is the library's sheet in hand: chosen here it is saved at once, and «Annulla» leaves it chosen.
  const firstCell = labelSheets.sheet.next_cell;
  const { refetch: reread, loading: sheetLoading } = labelSheets;
  useEffect(() => reread(), []); // eslint-disable-line react-hooks/exhaustive-deps
  const [outlines, setOutlines] = useState(false);
  const [page, setPage] = useState(0);
  const [attempt, setAttempt] = useState(0);
  const [pdf, setPdf] = useState<Uint8Array | null>(null);
  const [pages, setPages] = useState<number | null>(null);
  const [fetchProblem, setFetchProblem] = useState<unknown>(null);
  const [drawProblem, setDrawProblem] = useState<unknown>(null);
  const problem = fetchProblem ?? drawProblem;
  const canvas = useRef<HTMLCanvasElement>(null);

  const count = items.length;
  const plan = sheetPlan(format, firstCell, count);
  const sheets = pages ?? plan.sheets;
  const current = Math.min(page, sheets - 1);

  const body = useMemo(
    () => ({
      format,
      first_cell: firstCell,
      offset_mm: { x: offset.x, y: offset.y },
      outlines,
      lang: lang as 'it' | 'en',
      items,
    }),
    [format, firstCell, offset.x, offset.y, outlines, lang, items],
  );

  // The PDF is asked again 300 ms after the last change (at once the first time).
  const first = useRef(true);
  useEffect(() => {
    if (sheetLoading) return;
    let live = true;
    const wait = first.current ? 0 : 300;
    first.current = false;
    const timer = setTimeout(() => {
      client
        .labelsSheet({ ...body, mode: 'preview' })
        .then((r) => {
          if (!live) return;
          setPdf(r.bytes);
          setFetchProblem(null);
        })
        .catch((error: unknown) => {
          if (live) setFetchProblem(error);
        });
    }, wait);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [client, body, attempt, sheetLoading]);

  useEffect(() => {
    const target = canvas.current;
    if (!pdf || !target) return;
    let live = true;
    renderPdfPage(pdf, current, target)
      .then((n) => {
        if (!live) return;
        setPages(n);
        setDrawProblem(null);
      })
      .catch((error: unknown) => {
        if (live && !(error instanceof DrawSuperseded)) setDrawProblem(error);
      });
    return () => {
      live = false;
    };
  }, [pdf, current]);

  const queryClient = useQueryClient();
  const key = useLabelsKey();
  const create = useMutation({
    mutationFn: async (): Promise<{ kind: 'saved' | 'cancelled' | 'pending' } | { kind: 'failed'; error: unknown }> => {
      let id: string;
      try {
        id = (await client.createLabelBatch({ format, first_cell: firstCell, outlines, lang, items })).batch.id;
      } catch (error) {
        // Another batch waits already: the question comes first, or the same labels would come out twice.
        if (isPendingConflict(error)) return { kind: 'pending' };
        throw error;
      }
      // From here the batch exists and waits: whatever goes wrong, the question stays and «Apri il PDF» recovers it.
      try {
        const bytes = await client.labelBatchPdf(id, offset);
        const out = await platform.saveFile({
          suggestedName: fileName(new Date()),
          bytes,
          mime: 'application/pdf',
          filters: [{ name: 'PDF', extensions: ['pdf'] }],
        });
        if (out.saved) return { kind: 'saved' };
        // Closing the system window is not an error: the batch is thrown away and the preview stays open.
        await client.discardLabelBatch(id);
        return { kind: 'cancelled' };
      } catch (error) {
        return { kind: 'failed', error };
      }
    },
    onSuccess: async (out) => {
      // The numbers given to the books and the batch itself show on the page.
      await queryClient.invalidateQueries({ queryKey: key });
      if (out.kind === 'cancelled') return;
      onPending(out.kind === 'failed' ? { error: out.error } : {});
      onClose();
    },
  });

  const busy = create.isPending;
  const chooseCell = (n: number) => {
    labelSheets.setNextCell(Math.min(per, Math.max(1, n)));
    setPage(0);
  };
  const cellState = (n: number) => {
    const name = n === firstCell ? t('labels.preview.cell.start', { n }) : n < firstCell ? t('labels.preview.cell.used', { n }) : t('labels.preview.cell.free', { n });
    return { name, state: n === firstCell ? ('start' as const) : n < firstCell ? ('used' as const) : ('free' as const), pressed: n === firstCell };
  };
  const words = meterWords(format, firstCell, count);
  const hint =
    firstCell === 1 ? t('labels.preview.firstHintNone') : t('labels.preview.firstHint', { count: firstCell - 1, n: num(firstCell - 1) });
  const message = create.error ? apiErrorMessage(t, create.error) : problem ? apiErrorMessage(t, problem) : null;
  const info = FORMATS[format];

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next && !busy) onClose();
      }}
      title={t('labels.preview.title')}
      description={t('labels.preview.subtitle', {
        name: t(`labels.bar.formats.${format}`),
        w: info.w,
        h: info.h,
      })}
      closeLabel={t('common.close')}
      size="xl"
    >
      <div className={styles.root}>
        <div className={styles.sheetCol}>
          <div className={styles.sheet}>
            <canvas
              ref={canvas}
              className={styles.canvas}
              role="img"
              aria-label={t('labels.preview.alt', { n: current + 1, total: sheets })}
            />
            {!pdf && !problem ? (
              <p role="status" className={styles.loading}>
                {t('labels.preview.loading')}
              </p>
            ) : null}
            {current === 0 ? (
              <SheetGrid
                format={format}
                offset={offset}
                label={t('labels.preview.grid')}
                cell={cellState}
                onChoose={chooseCell}
                startTag={t('labels.preview.startHere')}
              />
            ) : null}
          </div>
        </div>

        <div className={styles.side}>
          {sheets > 1 ? (
            <div className={styles.pager}>
              <IconButton icon="chevron-left" size="sm" label={t('labels.preview.prev')} disabled={current === 0} onClick={() => setPage(current - 1)} />
              <span>{t('labels.preview.sheetOf', { n: current + 1, total: sheets })}</span>
              <IconButton
                icon="chevron-right"
                size="sm"
                label={t('labels.preview.next')}
                disabled={current >= sheets - 1}
                onClick={() => setPage(current + 1)}
              />
            </div>
          ) : null}

          {current === 0 ? (
          <section className={styles.block}>
            <h3 className={styles.caption}>{t('labels.preview.firstCell')}</h3>
            <Stepper
              label={t('labels.preview.firstCell')}
              text={String(firstCell)}
              decLabel={t('labels.preview.dec')}
              incLabel={t('labels.preview.inc')}
              decDisabled={firstCell <= 1}
              incDisabled={firstCell >= per}
              onDec={() => chooseCell(firstCell - 1)}
              onInc={() => chooseCell(firstCell + 1)}
              testId="first-cell"
            />
            <p className={styles.hint}>{hint}</p>
          </section>
          ) : null}

          <section className={styles.block}>
            <h3 className={styles.caption}>{t('labels.preview.onSheet')}</h3>
            <p className={styles.words} data-testid="meter-words">
              {t(words.key, { ...words.values, n: num(words.values.n ?? 0) })}
            </p>
            <dl className={styles.facts}>
              <div>
                <dt>{t('labels.preview.free')}</dt>
                <dd>{num(plan.free)}</dd>
              </div>
            </dl>
          </section>

          <label className={styles.outlines}>
            <input type="checkbox" checked={outlines} onChange={(e) => setOutlines(e.target.checked)} />
            <span>
              <span className={styles.outlinesName}>{t('labels.preview.outlines')}</span>
              <span className={styles.hint}>{t('labels.preview.outlinesHint')}</span>
            </span>
          </label>

          <p className={styles.note}>
            {t('labels.preview.noteBefore')}
            <button type="button" className={styles.link} onClick={onCalibrate}>
              {t('labels.preview.noteLink')}
            </button>
            {t('labels.preview.noteAfter')}
          </p>

          {message ? (
            <div role="alert" className={styles.error}>
              <span>{message}</span>
              <Button
                variant="ghost"
                size="sm"
                onClick={() => {
                  if (create.error) create.mutate();
                  else {
                    setFetchProblem(null);
                    setDrawProblem(null);
                    setAttempt((a) => a + 1);
                  }
                }}
              >
                {t('common.retry')}
              </Button>
            </div>
          ) : null}

          {labelSheets.error && !labelSheets.oldServer ? (
            <p role="alert" className={styles.error}>
              {apiErrorMessage(t, labelSheets.error)}
            </p>
          ) : null}

          <div className={styles.actions}>
            <Button variant="secondary" disabled={busy} onClick={onClose}>
              {t('common.cancel')}
            </Button>
            <Button variant="primary" icon="file" loading={busy} loadingLabel={t('labels.creating')} disabled={count === 0} onClick={() => create.mutate()}>
              {t('labels.create')}
            </Button>
          </div>
        </div>
      </div>
    </Dialog>
  );
}
