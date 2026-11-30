import type { ReactNode } from 'react';
import { useNavigate } from 'react-router';
import { Button, EmptyState, Icon } from '@bookeeper/ui/base';
import { useT } from '../shell/i18n';
import styles from './install.module.css';

export interface WizardStep {
  id: string;
  label: string;
  state: 'done' | 'current' | 'pending';
}

export interface WizardLayoutProps {
  title: string;
  subtitle: string;
  steps: WizardStep[];
  children: ReactNode;
}

/** Under the title bar a hairline; on the left the steps (232 px), on the right the panel of the step. */
export function WizardLayout({ title, subtitle, steps, children }: WizardLayoutProps) {
  const t = useT();
  return (
    <div className={styles.wizard}>
      <nav className={styles.side} aria-label={t('ainstall.layout.steps')}>
        <p className={styles.sideTitle}>{title}</p>
        <p className={styles.sideSub}>{subtitle}</p>
        <ol className={styles.steps}>
          {steps.map((step, i) => (
            <li key={step.id} className={styles.stepItem} aria-current={step.state === 'current' ? 'step' : undefined}>
              <span className={styles.num} data-state={step.state}>
                {step.state === 'done' ? <Icon name="check" size={14} /> : i + 1}
              </span>
              {step.label}
            </li>
          ))}
        </ol>
      </nav>
      {children}
    </div>
  );
}

/** The server of the route is not in the list. */
export function NotFound() {
  const t = useT();
  const navigate = useNavigate();
  return (
    <div className={styles.finish}>
      <EmptyState
        icon="alert"
        title={t('ainstall.layout.notFound.title')}
        text={t('ainstall.layout.notFound.text')}
        action={<Button onClick={() => navigate('/', { replace: true })}>{t('ainstall.layout.notFound.back')}</Button>}
      />
    </div>
  );
}
