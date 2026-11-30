import { Icon, Spinner } from '@bookeeper/ui/base';
import { FillBar } from '@bookeeper/ui/book';
import type { StepId } from '../bridge/types';
import { useT } from '../shell/i18n';
import styles from './StepList.module.css';

export type StepState = 'done' | 'running' | 'pending' | 'failed';

export interface StepItem {
  id: StepId;
  label: string;
  state: StepState;
  detail?: string;
  /** 0..1: a step that knows its progress shows the bar. */
  fraction?: number | null;
}

export interface StepListProps {
  steps: StepItem[];
}

/** The steps of an operation, in order: done, running (spinner, and the bar if it knows), waiting, failed. */
export function StepList({ steps }: StepListProps) {
  const t = useT();
  const current = steps.find((s) => s.state === 'running') ?? steps.find((s) => s.state === 'failed');
  return (
    <div>
      <ol className={styles.list}>
        {steps.map((step) => (
          <li key={step.id} className={styles.step} data-state={step.state} aria-current={step.state === 'running' ? 'step' : undefined}>
            <span className={styles.mark}>
              {step.state === 'done' ? (
                <span className={styles.done}>
                  <Icon name="check" size={16} />
                </span>
              ) : step.state === 'running' ? (
                <Spinner label={step.label} size={16} />
              ) : step.state === 'failed' ? (
                <span className={styles.failed}>
                  <Icon name="alert" size={16} />
                </span>
              ) : (
                <span className={styles.pending} />
              )}
            </span>
            <span className={styles.text}>{step.label}</span>
            {step.detail ? <span className={styles.detail}>{step.detail}</span> : null}
            {step.state === 'running' && typeof step.fraction === 'number' ? (
              <span className={styles.bar}>
                <FillBar value={step.fraction} tone="ok" label={step.label} />
              </span>
            ) : null}
          </li>
        ))}
      </ol>
      <div className={styles.announce} aria-live="polite">
        {current ? t(current.state === 'failed' ? 'admin.steps.announceFailed' : 'admin.steps.announce', { step: current.label }) : ''}
      </div>
    </div>
  );
}
