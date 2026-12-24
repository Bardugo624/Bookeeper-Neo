import { useState } from 'react';
import { Button } from '@bookeeper/ui/base';
import { Popover } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage, formatDate, formatRelativeDays } from '../../kit';
import { Stepper } from './CalibrateDialog';
import { useLabelsDevice } from './labelsDevice';
import { SheetGrid } from './SheetGrid';
import { FORMATS } from './sheetMath';
import { useLabelSheets } from './useLabelSheets';
import styles from './SheetPopover.module.css';

/** «Cambia foglio»: the sheet in hand drawn small, where the first free cell is touched; «Ho un foglio nuovo» starts again from 1. */
export function SheetPopover() {
  const t = useT();
  const [open, setOpen] = useState(false);
  return (
    <Popover
      open={open}
      onOpenChange={setOpen}
      label={t('labels.sheet.title')}
      side="top"
      align="end"
      trigger={
        <button type="button" className={styles.trigger}>
          {t('labels.sheet.change')}
        </button>
      }
    >
      <Body />
    </Popover>
  );
}

function Body() {
  const t = useT();
  const locale = useLocale();
  const { format } = useLabelsDevice();
  const { sheet, setNextCell, error } = useLabelSheets();
  const info = FORMATS[format];
  const next = sheet.next_cell;
  const cellState = (n: number) => {
    const name = n === next ? t('labels.preview.cell.start', { n }) : n < next ? t('labels.preview.cell.used', { n }) : t('labels.preview.cell.free', { n });
    return { name, state: n === next ? ('start' as const) : n < next ? ('used' as const) : ('free' as const), pressed: n === next };
  };

  // «Ultima modifica» is silent while nobody has ever chosen.
  let changed: string | null = null;
  const at = sheet.updated_at ?? null;
  if (at !== null) {
    const date = new Date(at * 1000);
    const days = Math.round((startOfDay(new Date()) - startOfDay(date)) / 86_400_000);
    const day = days >= 0 && days <= 1 ? formatRelativeDays(locale, at) : formatDate(locale, at);
    const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(date);
    const when = t('labels.sheet.when', { day, time });
    changed = sheet.updated_by ? t('labels.sheet.changedBy', { who: sheet.updated_by, when }) : t('labels.sheet.changed', { when });
  }

  return (
    <div className={styles.root} data-testid="sheet-popover">
      <div className={styles.paper}>
        <SheetGrid format={format} label={t('labels.preview.grid')} cell={cellState} onChoose={setNextCell} />
      </div>
      <div className={styles.side}>
        <h3 className={styles.title}>{t('labels.sheet.title')}</h3>
        <p className={styles.format}>{t('labels.started.format', { name: t(`labels.bar.formats.${format}`), w: info.w, h: info.h })}</p>
        <h4 className={styles.caption}>{t('labels.preview.firstCell')}</h4>
        <Stepper
          label={t('labels.preview.firstCell')}
          text={String(next)}
          decLabel={t('labels.preview.dec')}
          incLabel={t('labels.preview.inc')}
          decDisabled={next <= 1}
          incDisabled={next >= info.perSheet}
          onDec={() => setNextCell(next - 1)}
          onInc={() => setNextCell(next + 1)}
          testId="sheet-cell"
        />
        <div>
          <Button variant="secondary" onClick={() => setNextCell(1)}>
            {t('labels.sheet.fresh')}
          </Button>
        </div>
        <p className={styles.note}>
          {t('labels.sheet.shared')}
          {changed ? ` ${changed}` : ''}
        </p>
        {error ? (
          <p role="alert" className={styles.error}>
            {apiErrorMessage(t, error)}
          </p>
        ) : null}
      </div>
    </div>
  );
}

const startOfDay = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
