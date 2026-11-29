import type { ProviderStats } from '@bookeeper/api';
import { Button, Skeleton, Tag } from '@bookeeper/ui/base';
import { useLocale, useT } from '../../../../app/i18n';
import { DataTable, apiErrorMessage, type Column } from '../../../../kit';
import { SettingsBlock } from '../../SettingsBlock';
import { formatSeconds, sourceState } from './lookupModel';
import styles from './LookupSection.module.css';
import { useLookupStats } from './useLookupStats';

const DASH = '—';

export function LookupSection() {
  const t = useT();
  const locale = useLocale();
  const stats = useLookupStats();

  const clock = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
  const now = Date.now() / 1000;
  const name = (id: string) => {
    const key = `books.lookup.sources.names.${id}`;
    const text = t(key);
    return text === key ? id : text;
  };

  const columns: Column<ProviderStats>[] = [
    { id: 'name', header: t('settings.lookup.columns.source'), cell: (p) => name(p.id) },
    {
      id: 'state',
      header: t('settings.lookup.columns.state'),
      cell: (p) => {
        const s = sourceState(p, now);
        if (s.kind === 'paused') {
          return <Tag tone="warn">{t('settings.lookup.state.paused', { time: clock.format(new Date(s.until * 1000)) })}</Tag>;
        }
        if (s.kind === 'notSet') return <Tag tone="neutral">{t('settings.lookup.state.notSet')}</Tag>;
        return <Tag tone="ok">{t('settings.lookup.state.active')}</Tag>;
      },
    },
    {
      id: 'found',
      align: 'end',
      header: t('settings.lookup.columns.found'),
      cell: (p) => <span className={styles.num}>{p.calls > 0 ? t('settings.lookup.foundOf', { found: p.found, calls: p.calls }) : DASH}</span>,
    },
    {
      id: 'avg',
      align: 'end',
      header: t('settings.lookup.columns.avg'),
      cell: (p) => <span className={styles.num}>{p.calls > 0 ? formatSeconds(locale, p.avg_ms) : DASH}</span>,
    },
  ];

  let body;
  if (stats.isError) {
    body = (
      <div role="alert" className={styles.error}>
        <p className={styles.note}>{apiErrorMessage(t, stats.error)}</p>
        <Button variant="ghost" size="sm" onClick={() => void stats.refetch()}>
          {t('common.retry')}
        </Button>
      </div>
    );
  } else if (stats.isPending) {
    body = (
      <div aria-busy="true" className={styles.loading}>
        <Skeleton shape="line" width="60%" />
        <Skeleton shape="line" width="80%" />
        <Skeleton shape="line" width="45%" />
      </div>
    );
  } else {
    body = (
      <>
        <div className={styles.wide}>
          <DataTable label={t('settings.lookup.table')} columns={columns} rows={stats.data.providers} rowKey={(p) => p.id} />
        </div>
        <p className={styles.note}>{t('settings.lookup.since')}</p>
      </>
    );
  }

  return (
    <SettingsBlock span="full" title={t('settings.lookup.title')} description={t('settings.lookup.description')}>
      {body}
    </SettingsBlock>
  );
}
