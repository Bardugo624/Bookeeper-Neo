import { useCallback, useMemo, useState } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router';
import { EmptyState, Icon, Spinner } from '@bookeeper/ui/base';
import { useT } from '../../app/i18n';
import { Screen } from '../../kit';
import { useSession } from '../../session';
import { ShelfPicker, type PickedRow } from './ShelfPicker';
import { ShelfSession } from './ShelfSession';
import { ShelfSummary } from './ShelfSummary';
import type { SessionState } from './shelfReducer';
import { useShelfList } from './useShelfPick';
import styles from './Shelf.module.css';

function Body() {
  const t = useT();
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const shelves = useShelfList();
  const [picked, setPicked] = useState<PickedRow | null>(null);
  const [done, setDone] = useState<SessionState | null>(null);
  const [leftQuery, setLeftQuery] = useState(false);
  const finish = useCallback((state: SessionState) => setDone(state), []);

  // `?shelf=ID&row=N` (the row counted from 1, as on the label) starts on that row when it exists.
  const wanted = params.get('shelf');
  const rowParam = params.get('row') ?? '';
  const wantedRow = /^[1-9][0-9]?$/.test(rowParam) ? Number(rowParam) : 0;
  const fromQuery = shelves.data?.find((s) => s.id === wanted);
  const startId = fromQuery && wantedRow >= 1 && wantedRow <= fromQuery.rows ? fromQuery.id : null;
  const startName = fromQuery?.name ?? '';
  const start = useMemo<PickedRow | null>(
    () => (startId ? { shelfId: startId, shelfName: startName, row: wantedRow - 1 } : null),
    [startId, startName, wantedRow],
  );
  const active = picked ?? (leftQuery ? null : start);

  if (!picked && !leftQuery && wanted && shelves.isPending) {
    return (
      <div className={styles.stack}>
        <Spinner label={t('mscan.label.looking')} />
      </div>
    );
  }
  if (active && done) {
    return (
      <ShelfSummary
        state={done}
        onAgain={() => {
          setDone(null);
          setPicked(null);
          setLeftQuery(true);
        }}
        onClose={() => navigate('/scan')}
      />
    );
  }
  if (active) return <ShelfSession picked={active} shelves={shelves.data ?? []} onDone={finish} />;
  return <ShelfPicker onPick={setPicked} />;
}

/** `/scan/shelf`: fill one row by scanning the books in the order they stand. */
export function ShelfScanPage() {
  const t = useT();
  const role = useSession((s) => s.me?.user.role);
  const canWrite = role !== undefined && role !== 'guest';
  return (
    <Screen
      title={t('mscan.shelf.title')}
      leading={
        <Link to="/scan" className={styles.back} aria-label={t('mscan.shelf.back')}>
          <Icon name="chevron-left" size={22} />
        </Link>
      }
    >
      {canWrite ? (
        <Body />
      ) : (
        <EmptyState icon="alert" title={t('mscan.shelf.needPermission.title')} text={t('mscan.shelf.needPermission.text')} />
      )}
    </Screen>
  );
}
