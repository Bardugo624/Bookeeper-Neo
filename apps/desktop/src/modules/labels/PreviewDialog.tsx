import { useEffect, useMemo, useRef, useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import type { SheetItem } from '@bookeeper/api';
import { Button, IconButton } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient } from '../../session';
import { Stepper } from './CalibrateDialog';
import { useLabelsDevice } from './labelsDevice';
import { DrawSuperseded, renderPdfPage } from './pdfPreview';
import type { SavedSheet } from './SheetBar';
import { FORMATS, sheetPlan, type FormatId } from './sheetMath';
import styles from './PreviewDialog.module.css';

/** The sheets' grids, mm, on A4 (the core's table, `crates/bookeeper-core/src/labels`). */
interface Grid {
  cols: number;
  w: number;
  h: number;
  left: number;
  top: number;
  pitchX: number;
  pitchY: number;
}
const A4 = { w: 210, h: 297 };
const GRID: Record<FormatId, Grid> = {
  dorso: { cols: 5, w: 38.1, h: 21.2, left: 4.75, top: 10.7, pitchX: 40.6, pitchY: 21.2 },
  striscia: { cols: 4, w: 46, h: 11.1, left: 5.95, top: 15.95, pitchX: 50.7, pitchY: 12.7 },
  grande: { cols: 4, w: 48, h: 25, left: 9, top: 11, pitchX: 48, pitchY: 25 },
};

function fileName(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `etichette-${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}.pdf`;
}

export interface PreviewDialogProps {
  /** The ticked entries, in page order. */
  items: SheetItem[];
  onClose: () => void;
  /** The PDF is saved: the sheet bar asks «Le hai stampate?». */
  onSaved: (saved: SavedSheet) => void;
  /** The «calibra la stampante» link of the note. */
  onCalibrate: () => void;
}

/** «Anteprima»: the real sheet drawn by pdf.js, the cells to pick the first free one, and «Crea il PDF». */
export function PreviewDialog({ items, onClose, onSaved, onCalibrate }: PreviewDialogProps) {
  const t = useT();
  const locale = useLocale();
  const client = useClient();
  const platform = usePlatform();
  const { format, nextCell, offset } = useLabelsDevice();
  const per = FORMATS[format].perSheet;
  const grid = GRID[format];
  const lang = locale === 'en' ? 'en' : 'it';
  const num = (n: number) => n.toLocaleString(locale);

  const [firstCell, setFirstCell] = useState(nextCell);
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
  }, [client, body, attempt]);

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

  const create = useMutation({
    mutationFn: async () => {
      const result = await client.labelsSheet({ ...body, mode: 'print' });
      const name = fileName(new Date());
      const out = await platform.saveFile({
        suggestedName: name,
        bytes: result.bytes,
        mime: 'application/pdf',
        filters: [{ name: 'PDF', extensions: ['pdf'] }],
      });
      return { saved: out.saved, name, count: result.count };
    },
    onSuccess: (out) => {
      // Closing the system window is not an error: the preview stays open.
      if (!out.saved) return;
      onSaved({ fileName: out.name, count: out.count || count, firstCell, items });
      onClose();
    },
  });

  const busy = create.isPending;
  const onCellKey = (e: React.KeyboardEvent<HTMLButtonElement>, n: number) => {
    const step = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -grid.cols, ArrowDown: grid.cols }[e.key];
    if (!step) return;
    const next = n + step;
    if (next < 1 || next > per) return;
    e.preventDefault();
    chooseCell(next);
    requestAnimationFrame(() => document.querySelector<HTMLButtonElement>(`[data-cell="${next}"]`)?.focus());
  };
  const chooseCell = (n: number) => {
    setFirstCell(Math.min(per, Math.max(1, n)));
    setPage(0);
  };
  const cellName = (n: number) =>
    n === firstCell ? t('labels.preview.cell.start', { n }) : n < firstCell ? t('labels.preview.cell.used', { n }) : t('labels.preview.cell.free', { n });
  const pct = (mm: number, whole: number) => `${(mm / whole) * 100}%`;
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
        sheet: t('labels.preview.sheetOf', { n: current + 1, total: sheets }),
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
            {current === 0
              ? Array.from({ length: per }, (_, i) => {
                  const n = i + 1;
                  const col = i % grid.cols;
                  const row = Math.floor(i / grid.cols);
                  const state = n === firstCell ? styles.start : n < firstCell ? styles.used : styles.free;
                  return (
                    <button
                      key={n}
                      type="button"
                      className={`${styles.cell} ${state}`}
                      aria-label={cellName(n)}
                      aria-pressed={n === firstCell}
                      data-cell={n}
                      onKeyDown={(e) => onCellKey(e, n)}
                      style={{
                        left: pct(grid.left + col * grid.pitchX + offset.x, A4.w),
                        top: pct(grid.top + row * grid.pitchY + offset.y, A4.h),
                        width: pct(grid.w, A4.w),
                        height: pct(grid.h, A4.h),
                      }}
                      onClick={() => chooseCell(n)}
                    >
                      {n === firstCell ? (
                        <span
                          className={styles.tag}
                          aria-hidden="true"
                          data-h={grid.left + col * grid.pitchX + offset.x < A4.w / 2 ? 'left' : 'right'}
                          data-v={row === 0 ? 'below' : 'above'}
                        >
                          {t('labels.preview.startHere')}
                        </span>
                      ) : null}
                    </button>
                  );
                })
              : null}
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

          <section className={styles.block}>
            <h3 className={styles.caption}>{t('labels.preview.onSheet')}</h3>
            <dl className={styles.facts}>
              <div>
                <dt>{t('labels.preview.mine', { count, n: num(count) })}</dt>
                <dd>{t('labels.preview.range', { from: plan.from, to: plan.to })}</dd>
              </div>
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
