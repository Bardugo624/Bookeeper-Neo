import type { ReactNode } from 'react';
import styles from './PageTitle.module.css';

export interface PageTitleProps {
  title: string;
  /** The line under the title. */
  subtitle?: string;
  /** Buttons on the right. */
  actions?: ReactNode;
}

/** The title of a page (Lora 28), a quiet line under it, and the actions on the right. */
export function PageTitle({ title, subtitle, actions }: PageTitleProps) {
  return (
    <header className={styles.head}>
      <div className={styles.titles}>
        <h1 className={styles.title}>{title}</h1>
        {subtitle ? <p className={styles.sub}>{subtitle}</p> : null}
      </div>
      {actions ? <div className={styles.actions}>{actions}</div> : null}
    </header>
  );
}
