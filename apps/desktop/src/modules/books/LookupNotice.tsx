import { Link } from 'react-router';
import type { BookOut } from '@bookeeper/api';
import { Button } from '@bookeeper/ui/base';
import { SourceList, type SourceStatus } from '@bookeeper/ui/book';
import { useT } from '../../app';
import { apiErrorMessage } from '../../kit';
import { detailPath } from './format';
import type { LookupOutcome, LookupProviders } from './useIsbnLookup';
import styles from './BookForm.module.css';

const STATUS_KEY: Record<SourceStatus, string> = {
  found: 'found',
  empty: 'empty',
  error: 'down',
  timeout: 'down',
  rate_limited: 'limit',
  not_configured: 'notSet',
  pending: 'waiting',
};

/** The statuses of a source that did not answer. */
const FAILED = new Set(['error', 'timeout', 'rate_limited']);

/** The display name of a source id: the translated name, "Anna's Archive", or the id itself. */
export function sourceName(t: (key: string) => string, id: string): string {
  if (id === 'annas-archive') return "Anna's Archive";
  const key = `books.lookup.sources.names.${id}`;
  const name = t(key);
  // The i18n `t` returns the key path for a missing key; an unnamed id stays as it is.
  return name === key ? id : name;
}

/** The "Sources" box: one row per source the core asked, in its order. */
function Sources({ providers, onRetry, retrying }: { providers: LookupProviders; onRetry?: () => void; retrying?: boolean }) {
  const t = useT();
  if (providers.length === 0) return null;
  return (
    <SourceList
      title={t('books.lookup.sources.title')}
      sources={providers.map((p) => {
        const status = p.status as SourceStatus;
        return {
          id: p.id,
          name: sourceName(t, p.id),
          status,
          statusLabel: t(`books.lookup.sources.status.${STATUS_KEY[status] ?? 'down'}`),
        };
      })}
      retryLabel={t(retrying ? 'books.lookup.sources.retrying' : 'books.lookup.sources.retry')}
      retryName={t('books.lookup.sources.retryName')}
      onRetry={onRetry}
    />
  );
}

/** What the ISBN lookup said, above the form: the provider, "not found", an error, a duplicate. */
export function LookupNotice({ outcome }: { outcome: LookupOutcome | null }) {
  const t = useT();
  if (!outcome) return null;
  const existing = outcome.kind === 'failed' ? null : outcome.existing;
  return (
    <>
      {outcome.kind === 'found' ? (
        <p className={styles.notice} role="status">
          {outcome.providers.length > 0
            ? t('books.lookup.foundChecked')
            : t('books.lookup.found', { sources: outcome.metadata.sources.map((s) => sourceName(t, s)).join(', ') })}
        </p>
      ) : null}
      {outcome.kind === 'found' ? <Sources providers={outcome.providers} onRetry={outcome.retry} retrying={outcome.retrying} /> : null}
      {outcome.kind === 'notFound' ? (
        <p className={styles.notice} role="status">
          {t(outcome.providers.some((p) => FAILED.has(p.status)) ? 'books.lookup.notFoundRetry' : 'books.lookup.notFound')}
        </p>
      ) : null}
      {outcome.kind === 'notFound' ? <Sources providers={outcome.providers} onRetry={outcome.retry} retrying={outcome.retrying} /> : null}
      {outcome.kind === 'failed' ? (
        <p className={`${styles.notice} ${styles.warn}`} role="alert">
          {t('books.lookup.failed', { reason: apiErrorMessage(t, outcome.error) })}{' '}
          {outcome.retry ? (
            <Button variant="ghost" size="sm" onClick={outcome.retry} disabled={outcome.retrying}>
              {t(outcome.retrying ? 'books.lookup.sources.retrying' : 'books.lookup.sources.retry')}
            </Button>
          ) : null}
        </p>
      ) : null}
      <ExistingNotice existing={existing} />
    </>
  );
}

/** "This ISBN is already in the library", with a link to that copy. */
export function ExistingNotice({ existing }: { existing: BookOut | null }) {
  const t = useT();
  if (!existing) return null;
  return (
    <p className={`${styles.notice} ${styles.warn}`} role="alert">
      {t('books.lookup.exists', { title: existing.title })}{' '}
      <Link to={detailPath(existing.id)}>{t('books.lookup.openExisting')}</Link>
    </p>
  );
}
