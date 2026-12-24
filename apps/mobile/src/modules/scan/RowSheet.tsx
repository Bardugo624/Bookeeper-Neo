import { useEffect, useSyncExternalStore } from 'react';
import { useNavigate } from 'react-router';
import { useQuery } from '@tanstack/react-query';
import { ApiError } from '@bookeeper/api';
import { Button, Spinner } from '@bookeeper/ui/base';
import { useT } from '../../app/i18n';
import { BottomSheet, ErrorState, apiErrorMessage } from '../../kit';
import { usePlatform } from '../../platform';
import { useClient } from '../../session';
import sheet from './Sheet.module.css';
import styles from './RowSheet.module.css';

export interface RowSheetProps {
  /** The label code being read (`BK:412`, `SH:12.3`); `null` keeps the sheet closed. */
  code: string | null;
  canWrite: boolean;
  onClose: () => void;
}

/** Asks the server what a label is: a book opens its page, a shelf row opens this sheet. */
export function RowSheet({ code, canWrite, onClose }: RowSheetProps) {
  const t = useT();
  const navigate = useNavigate();
  const client = useClient();
  const { network } = usePlatform();
  const online = useSyncExternalStore(network.subscribe, network.online, () => true);
  const query = useQuery({
    queryKey: ['scan', 'label', code],
    enabled: code !== null && online,
    retry: false,
    gcTime: 0,
    staleTime: 0,
    refetchOnWindowFocus: false,
    queryFn: () => client.resolveLabel(code!),
  });
  const data = code !== null && online ? query.data : undefined;
  const bookId = data?.kind === 'book' ? data.book_id : null;

  useEffect(() => {
    if (bookId === null) return;
    onClose();
    navigate(`/books/${encodeURIComponent(bookId)}`);
  }, [bookId, navigate, onClose]);

  const isBook = code?.startsWith('BK:') ?? false;
  const isCabinet = code !== null && /^SH:\d+$/.test(code);
  let title = t('mscan.label.title');
  let body = (
    <div className={styles.loading} role="status" aria-label={t('mscan.label.looking')}>
      <Spinner label={t('mscan.label.looking')} />
    </div>
  );

  if (code !== null && !online) {
    body = <p className={styles.message}>{t('mscan.label.offline')}</p>;
  } else if (query.isError) {
    const missing = query.error instanceof ApiError && query.error.status === 404;
    if (missing) {
      const number = code?.slice(3) ?? '';
      body = <p className={styles.message}>{isBook ? t('mscan.label.noBook', { number }) : isCabinet ? t('mscan.label.noCabinet') : t('mscan.label.noRow')}</p>;
    } else {
      body = <ErrorState message={apiErrorMessage(t, query.error)} onRetry={() => void query.refetch()} />;
    }
  } else if (data?.kind === 'shelf') {
    title = t('mscan.label.cabinet');
    const shelfPath = encodeURIComponent(data.shelf_id);
    const numbers = Array.from({ length: Math.max(0, Math.min(data.rows, 12)) }, (_, i) => i + 1);
    body = (
      <>
        <p className={styles.code}>{data.label_code}</p>
        <p className={styles.name}>{data.shelf_name}</p>
        <p className={styles.room}>
          {[
            data.room_name,
            t('mscan.label.rows', { count: data.rows }),
            t('mscan.label.books', { count: data.book_count }),
          ]
            .filter(Boolean)
            .join(' · ')}
        </p>
        <div className={sheet.actions}>
          <Button variant="primary" onClick={() => navigate(`/shelves/${shelfPath}`)}>
            {t('mscan.label.open')}
          </Button>
        </div>
        {canWrite && numbers.length > 0 ? (
          <>
            <p className={styles.room}>{t('mscan.label.fillRow')}</p>
            <div className={styles.numbers}>
              {numbers.map((n) => (
                <Button
                  key={n}
                  variant="secondary"
                  aria-label={t('mscan.label.fillN', { row: n })}
                  onClick={() => navigate(`/scan/shelf?shelf=${shelfPath}&row=${n}`)}
                >
                  {n}
                </Button>
              ))}
            </div>
          </>
        ) : null}
      </>
    );
  } else if (data?.kind === 'row') {
    title = t('mscan.label.row');
    const shelfPath = encodeURIComponent(data.shelf_id);
    body = (
      <>
        <p className={styles.code}>{`${data.label_code} · ${data.row}`}</p>
        <p className={styles.name}>{t('mscan.label.where', { shelf: data.shelf_name, row: data.row })}</p>
        <p className={styles.room}>
          {data.room_name ? `${data.room_name} · ` : ''}
          {t('mscan.label.books', { count: data.book_count })}
        </p>
        <div className={sheet.actions}>
          {canWrite ? (
            <Button
              variant="primary"
              onClick={() => navigate(`/scan/shelf?shelf=${shelfPath}&row=${data.row}`)}
            >
              {t('mscan.label.fill')}
            </Button>
          ) : null}
          <Button variant={canWrite ? 'secondary' : 'primary'} onClick={() => navigate(`/shelves/${shelfPath}`)}>
            {t('mscan.label.see')}
          </Button>
        </div>
      </>
    );
  }

  return (
    <BottomSheet open={code !== null && bookId === null} onOpenChange={(open) => !open && onClose()} title={title}>
      {body}
    </BottomSheet>
  );
}
