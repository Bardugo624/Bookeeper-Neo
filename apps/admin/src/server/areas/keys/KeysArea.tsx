import { useCallback, useEffect, useState } from 'react';
import { useParams } from 'react-router';
import { Button, Icon, Input, Tag } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useBridge, useServers, type GoogleKeyInfo, type GoogleState, type ServerId, type SourceStat } from '../../../bridge';
import { PageTitle, Panel, SectionTitle } from '../../../kit';
import { useLocale, useT } from '../../../shell/i18n';
import styles from './KeysArea.module.css';

/** Where Google explains how to get a key. */
export const GOOGLE_KEY_URL = 'https://developers.google.com/books/docs/v1/using#APIKey';

/** The sources that need no key, in the order of the server. */
export const KEYLESS_SOURCES = ['sbn', 'open-library', 'loc', 'dnb', 'bnf', 'bne'] as const;

const TAG_TONE: Record<GoogleState, 'primary' | 'warn' | 'neutral'> = {
  active: 'primary',
  invalid: 'warn',
  quota: 'warn',
  none: 'neutral',
  unknown: 'neutral',
};

type Outcome = { kind: 'ok' | 'quota' | 'invalid_key' | 'unreachable' | 'failed' } | null;

function useKeysData(id: ServerId, hasAccount: boolean) {
  const bridge = useBridge();
  const [info, setInfo] = useState<GoogleKeyInfo | null>(null);
  const [stats, setStats] = useState<SourceStat[] | null>(null);
  const [failed, setFailed] = useState(false);

  const reload = useCallback(async () => {
    try {
      setInfo(await bridge.googleKeyInfo(id));
      setFailed(false);
    } catch {
      setFailed(true);
    }
    if (hasAccount) {
      try {
        setStats(await bridge.sourceStats(id));
      } catch {
        setStats(null);
      }
    } else {
      setStats(null);
    }
  }, [bridge, id, hasAccount]);

  useEffect(() => {
    void reload();
  }, [reload]);

  return { info, stats, failed, reload };
}

/** «Chiavi delle fonti»: the Google Books key (status, last four letters, try and save, remove) and the sources without a key. */
export function KeysArea() {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const { id = '' } = useParams();
  const { status: listStatus, servers } = useServers();
  const account = servers.find((s) => s.id === id)?.account ?? null;
  // Nothing is asked of the server's API before the list says whether there is an account.
  const { info, stats, failed, reload } = useKeysData(id, listStatus === 'ready' && account !== null);

  const [key, setKey] = useState('');
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<Outcome>(null);
  const [removing, setRemoving] = useState(false);

  const save = async (force: boolean) => {
    const value = key.trim();
    if (!value) return;
    setBusy(true);
    setOutcome(null);
    try {
      const res = await bridge.googleKeySave(id, value, force);
      if (res.saved) {
        setOutcome({ kind: res.status === 'quota' ? 'quota' : 'ok' });
        setKey('');
        await reload();
      } else if (res.status === 'unreachable') {
        setOutcome({ kind: 'unreachable' });
      } else {
        setOutcome({ kind: res.status === 'invalid_key' ? 'invalid_key' : 'failed' });
      }
    } catch {
      setOutcome({ kind: 'failed' });
    } finally {
      setBusy(false);
    }
  };

  const remove = async () => {
    setRemoving(false);
    setOutcome(null);
    try {
      await bridge.googleKeyRemove(id);
    } catch {
      setOutcome({ kind: 'failed' });
    }
    await reload();
  };

  const time = (iso: string) => new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hour12: false }).format(Date.parse(iso));

  const sourceState = (stat: SourceStat | undefined): { text: string; warn: boolean } | null => {
    if (!stat) return null;
    if (stat.pausedUntil && Date.parse(stat.pausedUntil) > Date.now()) {
      return { text: t('akeys.keys.sources.pausedUntil', { time: time(stat.pausedUntil) }), warn: true };
    }
    if (stat.calls > 0 && stat.failed >= stat.calls && stat.found === 0) return { text: t('akeys.keys.sources.noAnswer'), warn: true };
    if (stat.avgMs !== null) {
      const value = new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(stat.avgMs / 1000);
      return { text: t('akeys.keys.sources.answersIn', { time: t('akeys.keys.sources.seconds', { value }) }), warn: false };
    }
    return { text: t('akeys.keys.sources.answers'), warn: false };
  };

  const state: GoogleState = info?.status ?? 'unknown';
  const phraseKey = state === 'unknown' ? 'none' : state;

  return (
    <div className={styles.page}>
      <PageTitle title={t('akeys.keys.title')} subtitle={t('akeys.keys.subtitle')} />
      <div className={styles.stack}>
        {failed ? (
          <p role="alert" className={styles.error}>
            {t('akeys.keys.loadError')}
          </p>
        ) : null}
        {info ? (
          <Panel as="section" className={styles.google} aria-label={t('akeys.keys.google.name')}>
            <div className={styles.head}>
              <h2 className={styles.name}>{t('akeys.keys.google.name')}</h2>
              <Tag tone={TAG_TONE[state]}>{t(`admin.google.${state}`)}</Tag>
              {info.last4 ? <span className={styles.last4}>{t('akeys.keys.google.keyEnd', { last4: info.last4 })}</span> : null}
            </div>
            <p className={styles.phrase}>{t(`akeys.keys.google.phrase.${phraseKey}`)}</p>

            {info.editable ? (
              <div className={styles.form}>
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    void save(false);
                  }}
                >
                  <label htmlFor="google-key" className={styles.hint}>
                    {t('akeys.keys.google.newKey')}
                  </label>
                  <div className={styles.row}>
                    <Input
                      id="google-key"
                      className={styles.input}
                      value={key}
                      placeholder={t('akeys.keys.google.placeholder')}
                      autoComplete="off"
                      spellCheck={false}
                      onChange={(e) => setKey(e.target.value)}
                    />
                    <Button type="submit" variant="primary" disabled={key.trim() === ''} loading={busy} loadingLabel={t('akeys.keys.google.saving')}>
                      {t('akeys.keys.google.save')}
                    </Button>
                  </div>
                </form>
                <p className={styles.hint}>
                  {t('akeys.keys.google.hint')}{' '}
                  <button type="button" className={styles.link} onClick={() => void bridge.openExternal(GOOGLE_KEY_URL).catch(() => undefined)}>
                    {t('akeys.keys.google.howTo')}
                  </button>
                </p>
                {outcome?.kind === 'unreachable' ? (
                  <div className={styles.ask} role="status">
                    <span className={styles.result}>{t('akeys.keys.google.result.unreachable')}</span>
                    <Button size="sm" onClick={() => void save(true)} disabled={busy}>
                      {t('akeys.keys.google.forceSave')}
                    </Button>
                  </div>
                ) : outcome ? (
                  <p className={styles.result} role="status" data-tone={outcome.kind === 'invalid_key' || outcome.kind === 'failed' ? 'warn' : undefined}>
                    {t(`akeys.keys.google.result.${outcome.kind}`)}
                  </p>
                ) : null}
                {info.last4 || state !== 'none' ? (
                  <div className={styles.remove}>
                    <Button variant="ghost" onClick={() => setRemoving(true)}>
                      {t('akeys.keys.google.remove')}
                    </Button>
                  </div>
                ) : null}
              </div>
            ) : (
              <p className={styles.notEditable}>{t('akeys.keys.google.notEditable')}</p>
            )}
          </Panel>
        ) : null}

        <section className={styles.sources}>
          <SectionTitle>{t('akeys.keys.sources.title')}</SectionTitle>
          <Panel as="div">
            <ul className={styles.rows}>
              {KEYLESS_SOURCES.map((source) => {
                const s = sourceState(stats?.find((x) => x.id === source));
                return (
                  <li key={source} className={styles.source}>
                    {s ? (
                      <span className={styles.mark} data-state={s.warn ? 'warn' : 'ok'}>
                        <Icon name={s.warn ? 'alert' : 'check'} size={16} />
                      </span>
                    ) : null}
                    <span>{t(`akeys.keys.sources.names.${source}`)}</span>
                    {s ? (
                      <span className={styles.state} data-state={s.warn ? 'warn' : 'ok'}>
                        {s.text}
                      </span>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          </Panel>
        </section>
      </div>

      <Dialog
        open={removing}
        onOpenChange={setRemoving}
        title={t('akeys.keys.google.removeDialog.title')}
        description={t('akeys.keys.google.removeDialog.text')}
        closeLabel={t('admin.common.close')}
        footer={
          <div className={styles.dialogActions}>
            <Button variant="ghost" onClick={() => setRemoving(false)}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="primary" onClick={() => void remove()}>
              {t('akeys.keys.google.removeDialog.confirm')}
            </Button>
          </div>
        }
      />
    </div>
  );
}
