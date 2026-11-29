import type { ProviderStats } from '@bookeeper/api';
import { Button, Skeleton } from '@bookeeper/ui/base';
import { useLocale, useT } from '../../../../app/i18n';
import { DataTable, apiErrorMessage, type Column } from '../../../../kit';
import { SettingsBlock } from '../../SettingsBlock';
import { formatSeconds, sourceState } from './lookupModel';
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
        if (s.kind === 'paused') return t('settings.lookup.state.paused', { time: clock.format(new Date(s.until * 1000)) });
        return t(s.kind === 'notSet' ? 'settings.lookup.state.notSet' : 'settings.lookup.state.active');
      },
    },
    {
      id: 'found',
      header: t('settings.lookup.columns.found'),
      cell: (p) => (p.calls > 0 ? t('settings.lookup.foundOf', { found: p.found, calls: p.calls }) : DASH),
    },
    {
      id: 'avg',
      header: t('settings.lookup.columns.avg'),
      cell: (p) => (p.calls > 0 ? formatSeconds(locale, p.avg_ms) : DASH),
    },
  ];

  let body;
  if (stats.isError) {
    body = (
      <div role="alert">
        <p>{apiErrorMessage(t, stats.error)}</p>
        <Button variant="ghost" size="sm" onClick={() => void stats.refetch()}>
          {t('common.retry')}
        </Button>
      </div>
    );
  } else if (stats.isPending) {
    body = (
      <div aria-busy="true">
        <Skeleton />
        <Skeleton />
        <Skeleton />
      </div>
    );
  } else {
    body = (
      <>
        <DataTable label={t('settings.lookup.table')} columns={columns} rows={stats.data.providers} rowKey={(p) => p.id} />
        <p>{t('settings.lookup.since')}</p>
      </>
    );
  }

  return (
    <SettingsBlock span="full" title={t('settings.lookup.title')} description={t('settings.lookup.description')}>
      {body}
    </SettingsBlock>
  );
}
