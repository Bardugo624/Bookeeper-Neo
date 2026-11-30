import { useEffect, useState } from 'react';
import { Spinner } from '@bookeeper/ui/base';
import { SourceList, type SourceStatus } from '@bookeeper/ui/book';
import { useT } from '../../app/i18n';
import { BottomSheet, ErrorState, apiErrorMessage } from '../../kit';
import { AddWishSheet } from '../wishlist';
import type { Isbn } from './isbn';
import { AddedBody } from './AddedBody';
import { FoundBody } from './FoundBody';
import { LocalBody } from './LocalBody';
import { NoneBody } from './NoneBody';
import { OfflineBody } from './OfflineBody';
import { OwnedBody } from './OwnedBody';
import { useAddBook } from './useAddBook';
import { useIsbnLookup, type Providers } from './useIsbnLookup';
import styles from './Sheet.module.css';

export interface ResultSheetProps {
  /** The code being looked at; `null` keeps the sheet closed. */
  isbn: Isbn | null;
  canWrite: boolean;
  onClose: () => void;
  /** A book was created (not a duplicate). */
  onAdded: () => void;
}

const NAMES: Record<string, string> = {
  sbn: 'mscan.sources.name.sbn',
  'google-books': 'mscan.sources.name.google',
  'open-library': 'mscan.sources.name.openLibrary',
  loc: 'mscan.sources.name.loc',
  dnb: 'mscan.sources.name.dnb',
  bnf: 'mscan.sources.name.bnf',
  bne: 'mscan.sources.name.bne',
};
const WORDS: Record<SourceStatus, string> = {
  found: 'found',
  empty: 'empty',
  error: 'down',
  timeout: 'down',
  rate_limited: 'limit',
  not_configured: 'key',
  pending: 'pending',
};

function Sources({ providers, onRetry }: { providers: Providers; onRetry: () => Promise<void> }) {
  const t = useT();
  const [retrying, setRetrying] = useState(false);
  useEffect(() => setRetrying(false), [providers]);
  if (providers.length === 0) return null;
  return (
    <SourceList
      touch
      title={t('mscan.sources.title')}
      retryLabel={t('mscan.sources.retry')}
      retryName={t('mscan.sources.retryName')}
      onRetry={
        retrying
          ? undefined
          : () => {
              setRetrying(true);
              void onRetry().finally(() => setRetrying(false));
            }
      }
      sources={providers.map((p) => ({
        id: p.id,
        name: t(NAMES[p.id] ?? p.id),
        status: p.status,
        statusLabel: t(`mscan.sources.status.${WORDS[p.status]}`),
      }))}
    />
  );
}

export function ResultSheet({ isbn, canWrite, onClose, onAdded }: ResultSheetProps) {
  const t = useT();
  const lookup = useIsbnLookup(isbn);
  const add = useAddBook(onAdded);
  const reset = add.reset;
  const key = isbn?.isbn13;
  const [wishing, setWishing] = useState(false);
  useEffect(() => {
    reset();
    setWishing(false);
  }, [key, reset]);

  const addError = add.isError ? apiErrorMessage(t, add.error) : null;
  const data = lookup.data;
  const added = add.data;

  let title = t('mscan.sheet.looking');
  let body = (
    <div className={styles.loading} role="status" aria-label={t('mscan.sheet.looking')}>
      <Spinner label={t('mscan.sheet.looking')} />
    </div>
  );

  if (added) {
    title = added.book.title;
    body =
      added.kind === 'created' ? <AddedBody book={added.book} onAnother={onClose} /> : <OwnedBody book={added.book} />;
  } else if (lookup.isError) {
    title = t('mscan.sheet.error.title');
    body = <ErrorState message={apiErrorMessage(t, lookup.error)} onRetry={() => void lookup.refetch()} />;
  } else if (data && isbn) {
    if (data.kind === 'owned') {
      title = data.book.title;
      body = <OwnedBody book={data.book} />;
    } else if (data.kind === 'local') {
      title = data.entry.title;
      body = <LocalBody entry={data.entry} />;
    } else if (data.kind === 'offline') {
      title = t('mscan.sheet.offline.title');
      body = <OfflineBody isbn13={isbn.isbn13} syncedAt={data.syncedAt} />;
    } else if (data.kind === 'found') {
      title = data.meta.title ?? '';
      body = (
        <>
          <FoundBody
            meta={data.meta}
            isbn13={isbn.isbn13}
            canWrite={canWrite}
            adding={add.isPending}
            error={addError}
            onAdd={() =>
              add.mutate({
                isbn,
                meta: data.meta,
                title: data.meta.title ?? '',
              })
            }
            onWish={() => setWishing(true)}
          />
          <Sources providers={data.providers} onRetry={() => lookup.retrySources()} />
        </>
      );
    } else {
      title = t('mscan.sheet.none.title');
      body = (
        <>
          <NoneBody
            isbn13={isbn.isbn13}
            sourceFailed={data.providers.some((p) => ['error', 'timeout', 'rate_limited'].includes(p.status))}
            canWrite={canWrite}
            adding={add.isPending}
            error={addError}
            onAdd={(typed) => add.mutate({ isbn, title: typed })}
          />
          <Sources providers={data.providers} onRetry={() => lookup.retrySources()} />
        </>
      );
    }
  }

  // One sheet at a time: the wish form takes the place of the result and gives it back when dismissed.
  const wish = wishing && data?.kind === 'found' && isbn ? data.meta : null;

  return (
    <>
      <BottomSheet open={isbn !== null && !wish} onOpenChange={(open) => !open && onClose()} title={title}>
        {body}
      </BottomSheet>
      {wish && isbn ? (
        <AddWishSheet
          initial={{
            isbn: isbn.isbn13,
            title: wish.title ?? '',
            authors: wish.authors,
          }}
          onDone={() => {
            setWishing(false);
            onClose();
          }}
          onCancel={() => setWishing(false)}
        />
      ) : null}
    </>
  );
}
