import { Button } from '../base/Button';
import { cx } from '../base/cx';
import styles from './SourceList.module.css';

export type SourceStatus = 'found' | 'empty' | 'error' | 'timeout' | 'rate_limited' | 'not_configured' | 'pending';

export interface SourceItem {
  id: string;
  name: string;
  status: SourceStatus;
  /** Already translated by the app. */
  statusLabel: string;
}

export interface SourceListProps {
  title: string;
  sources: SourceItem[];
  /** Visible text of the retry button (already translated). */
  retryLabel?: string;
  /** Accessible name of the retry button; defaults to `retryLabel`. */
  retryName?: string;
  onRetry?: () => void;
  /** Phone: the retry button is at least 44 px tall and wide. */
  touch?: boolean;
}

const FAILED: readonly SourceStatus[] = ['error', 'timeout', 'rate_limited'];

function dotClass(status: SourceStatus): string {
  if (status === 'found') return styles.found ?? '';
  if (FAILED.includes(status)) return styles.warn ?? '';
  if (status === 'pending') return cx(styles.hollow, styles.pending);
  return styles.hollow ?? '';
}

export function SourceList({ title, sources, retryLabel, retryName, onRetry, touch }: SourceListProps) {
  const canRetry = Boolean(onRetry && retryLabel) && sources.some((s) => FAILED.includes(s.status));
  return (
    <section className={styles.box}>
      <div className={styles.head}>
        <h3 className={styles.title}>{title}</h3>
        {canRetry ? (
          <Button variant="ghost" size="sm" className={cx(styles.retry, touch && styles.retryTouch)} onClick={onRetry} aria-label={retryName ?? retryLabel}>
            {retryLabel}
          </Button>
        ) : null}
      </div>
      <ul className={styles.list}>
        {sources.map((s) => (
          <li key={s.id} className={styles.row} aria-label={`${s.name}: ${s.statusLabel.toLowerCase()}`}>
            <span className={styles.who}>
              <span className={cx(styles.dot, dotClass(s.status))} aria-hidden="true" data-status={s.status} />
              <span className={styles.name}>{s.name}</span>
            </span>
            <span className={styles.state}>{s.statusLabel}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}
