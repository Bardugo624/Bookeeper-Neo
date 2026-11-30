import { useCallback, useMemo, useState } from 'react';
import { Button } from '@bookeeper/ui/base';
import { useServers, type ServerId } from '../bridge';
import { PageTitle } from '../kit';
import { useLocale, useT } from '../shell/i18n';
import { AddCard } from './AddCard';
import { FirstRun } from './FirstRun';
import { ServerCard } from './ServerCard';
import styles from './ServersView.module.css';
import { summaryLine } from './summary';
import { useNow } from './useNow';

/** «I tuoi server»: the cards in alphabetical order, the dashed box last; the first run when there are none. */
export function ServersView() {
  const t = useT();
  const locale = useLocale();
  const { status, servers, reload } = useServers();
  const now = useNow();
  const [working, setWorking] = useState<ReadonlySet<ServerId>>(new Set());

  const onWorkingChange = useCallback((id: ServerId, on: boolean) => {
    setWorking((prev) => {
      if (prev.has(id) === on) return prev;
      const next = new Set(prev);
      if (on) next.add(id);
      else next.delete(id);
      return next;
    });
  }, []);

  // Alphabetical, and it does not change with the state.
  const sorted = useMemo(() => {
    const collator = new Intl.Collator(locale);
    return [...servers].sort((a, b) => collator.compare(a.name, b.name));
  }, [servers, locale]);

  // While the list loads the page keeps its frame: the title, and nothing under it.
  if (status === 'loading') {
    return (
      <div className={styles.page} aria-busy="true">
        <PageTitle title={t('alist.title')} />
      </div>
    );
  }
  if (status === 'error') {
    return (
      <div className={styles.page}>
        <p role="alert" className={styles.error}>
          {t('alist.error.text')}
        </p>
        <Button onClick={() => void reload()}>{t('alist.error.retry')}</Button>
      </div>
    );
  }
  if (servers.length === 0) return <FirstRun />;

  return (
    <div className={styles.page}>
      <PageTitle title={t('alist.title')} subtitle={summaryLine(servers, working, t, now)} />
      <div className={styles.grid}>
        {sorted.map((server) => (
          <ServerCard key={server.id} server={server} onWorkingChange={onWorkingChange} />
        ))}
        <AddCard />
      </div>
    </div>
  );
}
