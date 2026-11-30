import { useState, type FormEvent, type ReactNode } from 'react';
import { Button } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { asAdminError, useLiveOp, type OpOutcome, type StepId } from '../../../bridge';
import { StepList, TechDetails, type StepItem } from '../../../kit';
import { useT } from '../../../shell/i18n';
import styles from './OpDialog.module.css';

export interface OpDialogProps {
  id: string;
  title: string;
  description: string;
  /** The steps the operation is known to go through; without them, the ones that arrive. */
  expected?: StepId[];
  runLabel: string;
  doneText: string;
  /** The form fields, above the steps. */
  children?: ReactNode;
  /** Runs the operation; `null` resolves a call that has no outcome. */
  run(): Promise<OpOutcome | null>;
  canRun?: boolean;
  /** Called when the dialog goes away; `changed` tells whether the operation went through. */
  onClose(changed: boolean): void;
}

/** A dialog that runs one operation and tells it in steps, with «Dettagli tecnici» and the sentence of the error. */
export function OpDialog({ id, title, description, expected, runLabel, doneText, children, run, canRun = true, onClose }: OpDialogProps) {
  const t = useT();
  const live = useLiveOp(id);
  const [state, setState] = useState<'idle' | 'running' | 'done' | 'failed'>('idle');
  const [error, setError] = useState<string | null>(null);

  const submit = async (e?: FormEvent) => {
    e?.preventDefault();
    if (!canRun || state === 'running') return;
    live.reset();
    setState('running');
    setError(null);
    try {
      const outcome = await run();
      if (outcome && !outcome.ok) {
        setError(t(`admin.errors.${outcome.error}`));
        setState('failed');
      } else {
        setState('done');
      }
    } catch (err) {
      setError(t(`admin.errors.${asAdminError(err).code}`));
      setState('failed');
    }
  };

  const seen = new Map(live.steps.map((s) => [s.step, s]));
  const ids = expected ?? live.steps.map((s) => s.step);
  const steps: StepItem[] = ids.map((step) => {
    const ev = seen.get(step);
    const stepState: StepItem['state'] =
      ev?.state === 'done' ? 'done' : ev?.state === 'failed' ? 'failed' : ev?.state === 'running' ? 'running' : 'pending';
    return { id: step, label: t(`admin.steps.${step}`), state: stepState, fraction: ev?.fraction ?? null };
  });
  const started = state !== 'idle';

  return (
    <Dialog
      open
      onOpenChange={(open) => !open && state !== 'running' && onClose(state === 'done')}
      title={title}
      description={description}
      closeLabel={t('admin.common.close')}
      footer={
        state === 'done' ? (
          <Button variant="primary" onClick={() => onClose(true)}>
            {t('admin.common.close')}
          </Button>
        ) : (
          <>
            <Button variant="ghost" disabled={state === 'running'} onClick={() => onClose(false)}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="primary" loading={state === 'running'} loadingLabel={runLabel} disabled={!canRun} onClick={() => void submit()}>
              {state === 'failed' ? t('admin.common.retry') : runLabel}
            </Button>
          </>
        )
      }
    >
      <form className={styles.body} onSubmit={(e) => void submit(e)}>
        {state === 'done' || state === 'running' ? null : children}
        {started && steps.length > 0 ? <StepList steps={steps} /> : null}
        {state === 'done' ? <p className={styles.done}>{doneText}</p> : null}
        {error ? (
          <p className={styles.error} role="alert">
            {error}
          </p>
        ) : null}
        {started ? <TechDetails lines={live.lines} /> : null}
      </form>
    </Dialog>
  );
}
