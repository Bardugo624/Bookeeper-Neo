import { useState } from 'react';
import { useMutation } from '@tanstack/react-query';
import { Button, Icon } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useLocale, useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient } from '../../session';
import { useLabelsDevice } from './labelsDevice';
import styles from './CalibrateDialog.module.css';

export const OFFSET_MIN = -5;
export const OFFSET_MAX = 5;
export const OFFSET_STEP = 0.5;

/** Keeps a printer shift on the half-millimetre grid, inside −5…5. */
export const clampOffset = (v: number) => Math.min(OFFSET_MAX, Math.max(OFFSET_MIN, Math.round(v / OFFSET_STEP) * OFFSET_STEP));

export interface StepperProps {
  /** Names the group; the buttons are named by `decLabel` and `incLabel`. */
  label: string;
  /** The value as written. */
  text: string;
  onDec: () => void;
  onInc: () => void;
  decLabel: string;
  incLabel: string;
  decDisabled?: boolean;
  incDisabled?: boolean;
  testId?: string;
}

/** The − value + control of the preview and of the calibration. */
export function Stepper({ label, text, onDec, onInc, decLabel, incLabel, decDisabled, incDisabled, testId }: StepperProps) {
  return (
    <div className={styles.stepper} role="group" aria-label={label}>
      <button type="button" className={styles.step} aria-label={decLabel} disabled={decDisabled} onClick={onDec}>
        <Icon name="minus" size={18} />
      </button>
      <span className={styles.value} aria-live="polite" data-testid={testId}>
        {text}
      </span>
      <button type="button" className={styles.step} aria-label={incLabel} disabled={incDisabled} onClick={onInc}>
        <Icon name="plus" size={18} />
      </button>
    </div>
  );
}

function dateStamp(d: Date): string {
  const p = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

export interface CalibrateDialogProps {
  open: boolean;
  onClose: () => void;
}

/** «Calibra la stampante»: the test page, and the shift that brings the labels back on the sheet. */
export function CalibrateDialog({ open, onClose }: CalibrateDialogProps) {
  // The inner body restarts from the saved shift every time the dialog opens.
  return open ? <Body onClose={onClose} /> : null;
}

function Body({ onClose }: { onClose: () => void }) {
  const t = useT();
  const locale = useLocale();
  const client = useClient();
  const platform = usePlatform();
  const { format, offset, setOffset } = useLabelsDevice();
  const [x, setX] = useState(offset.x);
  const [y, setY] = useState(offset.y);

  const fmt = new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1, signDisplay: 'exceptZero' });
  const text = (v: number) => t('labels.calibrate.value', { v: fmt.format(v) });

  const test = useMutation({
    mutationFn: async () => {
      const { bytes } = await client.labelsSheet({
        mode: 'test',
        format,
        first_cell: 1,
        offset_mm: { x, y },
        outlines: false,
        lang: locale === 'en' ? 'en' : 'it',
        items: [],
      });
      return platform.saveFile({
        suggestedName: `${locale === 'en' ? 'test-page' : 'pagina-di-prova'}-${dateStamp(new Date())}.pdf`,
        bytes,
        mime: 'application/pdf',
        filters: [{ name: 'PDF', extensions: ['pdf'] }],
      });
    },
  });

  const save = () => {
    setOffset({ x, y });
    onClose();
  };
  const axis = (key: 'horizontal' | 'vertical', v: number, set: (n: number) => void) => (
    <div className={styles.axis}>
      <p className={styles.axisName}>{t(`labels.calibrate.${key}`)}</p>
      <p className={styles.axisHint}>{t(`labels.calibrate.${key}Hint`)}</p>
      <Stepper
        label={t(`labels.calibrate.${key}`)}
        text={text(v)}
        decLabel={t('labels.calibrate.less', { axis: t(`labels.calibrate.${key}`) })}
        incLabel={t('labels.calibrate.more', { axis: t(`labels.calibrate.${key}`) })}
        decDisabled={v <= OFFSET_MIN}
        incDisabled={v >= OFFSET_MAX}
        onDec={() => set(clampOffset(v - OFFSET_STEP))}
        onInc={() => set(clampOffset(v + OFFSET_STEP))}
        testId={`offset-${key}`}
      />
    </div>
  );

  return (
    <Dialog
      open
      size="wide"
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
      title={t('labels.calibrate.title')}
      description={t('labels.calibrate.subtitle')}
      closeLabel={t('common.close')}
      footer={
        <div className={styles.footer}>
          <Button variant="ghost" onClick={() => (setX(0), setY(0))}>
            {t('labels.calibrate.reset')}
          </Button>
          <span className={styles.spacer} />
          <Button variant="secondary" onClick={onClose}>
            {t('common.cancel')}
          </Button>
          <Button variant="primary" onClick={save}>
            {t('labels.calibrate.save')}
          </Button>
        </div>
      }
    >
      <ol className={styles.steps}>
        <li className={styles.step1}>
          <span className={styles.num} aria-hidden="true">1</span>
          <div className={styles.stepBody}>
            <p className={styles.lead}>{t('labels.calibrate.step1')}</p>
            <Button variant="secondary" icon="file" loading={test.isPending} loadingLabel={t('labels.creating')} onClick={() => test.mutate()}>
              {t('labels.calibrate.testPage')}
            </Button>
            {test.error ? (
              <p role="alert" className={styles.error}>
                {apiErrorMessage(t, test.error)}
              </p>
            ) : null}
          </div>
        </li>
        <li>
          <span className={styles.num} aria-hidden="true">2</span>
          <div className={styles.stepBody}>
            <p className={styles.lead}>{t('labels.calibrate.step2')}</p>
            <p className={styles.hint}>{t('labels.calibrate.step2Hint')}</p>
            <div className={styles.sketch} aria-hidden="true">
              {Array.from({ length: 6 }, (_, i) => (
                <span key={i} className={styles.cell} />
              ))}
            </div>
          </div>
        </li>
        <li>
          <span className={styles.num} aria-hidden="true">3</span>
          <div className={styles.stepBody}>
            <p className={styles.lead}>{t('labels.calibrate.step3')}</p>
            <div className={styles.axes}>
              {axis('horizontal', x, setX)}
              {axis('vertical', y, setY)}
            </div>
          </div>
        </li>
      </ol>
    </Dialog>
  );
}
