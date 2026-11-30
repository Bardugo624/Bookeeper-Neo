import { useEffect, useState } from 'react';
import { Button, Icon } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useBridge } from '../bridge';
import { asAdminError } from '../bridge/errors';
import type { ApiAccount, ServerId, ServerSummary, TlsInfo } from '../bridge/types';
import { CopyField, Panel } from '../kit';
import { useLocale, useT } from '../shell/i18n';
import { InviteCard } from './InviteStep';
import { Verdict } from './parts';
import { addressUrl, errorText } from './record';
import styles from './install.module.css';

export interface DoneStepProps {
  id: ServerId;
  server: ServerSummary | null;
  /** The owner account made in «Il primo invito», if any. */
  account: ApiAccount | null;
  /** Closes the installation record, then goes where it says. */
  onLeave(to: 'server' | 'all'): Promise<void>;
}

/** «Fatto»: the server answers; where the apps connect; the reminder of the first invitation; «Vai al server». */
export function DoneStep({ id, server, account, onLeave }: DoneStepProps) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const [tls, setTls] = useState<TlsInfo | null>(null);
  const [version, setVersion] = useState<string | null>(server?.status?.facts.version ?? null);
  const [dialog, setDialog] = useState<{ origin: HTMLElement | null } | null>(null);
  const [leaving, setLeaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Whether the first invite still waits: `ownerInvite` answered (true), or said `setup_closed` — the library exists (false). Unknown (null) until it answers.
  const [inviteWaiting, setInviteWaiting] = useState<boolean | null>(null);
  const hasAccount = Boolean(account || server?.account);

  useEffect(() => {
    let alive = true;
    bridge.tlsInfo(id).then(
      (v) => alive && setTls(v),
      () => undefined,
    );
    bridge.serverCheck(id).then(
      (s) => {
        if (!alive) return;
        if (s.facts.version) setVersion(s.facts.version);
      },
      () => undefined,
    );
    // Once, without waiting for a click: a refusal `setup_closed` says the library exists, an answer says the invite still waits.
    if (!hasAccount) {
      bridge.ownerInvite(id, false).then(
        () => alive && setInviteWaiting((w) => w ?? true),
        (e: unknown) => {
          if (alive && asAdminError(e).code === 'setup_closed') setInviteWaiting(false);
        },
      );
    }
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [bridge, id]);

  const name = server?.name ?? '';
  const date =
    tls?.notAfter && !Number.isNaN(Date.parse(tls.notAfter))
      ? new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(new Date(tls.notAfter))
      : null;
  const kind: 'webpki' | 'self' | 'none' = tls?.kind === 'webpki' && date ? 'webpki' : tls?.kind === 'self' && tls.phrase ? 'self' : 'none';
  const sentence = version
    ? t(`ainstall.done.sentence.${kind}`, { name, version, date: date ?? '', phrase: tls?.phrase ?? '' })
    : t(`ainstall.done.sentenceNoVersion.${kind}`, { name, date: date ?? '', phrase: tls?.phrase ?? '' });

  const url = addressUrl(server);
  const inviteUnused = !hasAccount && inviteWaiting === true;

  const leave = async (to: 'server' | 'all') => {
    setLeaving(true);
    setError(null);
    try {
      await onLeave(to);
    } catch (e) {
      setError(errorText(t, e));
      setLeaving(false);
    }
  };

  return (
    <section className={styles.finish} aria-labelledby="install-title">
      <div className={styles.finishInner}>
        <span className={styles.finishMark} aria-hidden="true">
          <Icon name="check" size={24} />
        </span>
        <h2 id="install-title" className={styles.finishTitle}>
          {t('ainstall.done.title')}
        </h2>
        <p className={styles.finishSentence}>{sentence}</p>
        {url ? (
          <Panel as="section" className={styles.card2} aria-label={t('ainstall.done.forApps')}>
            <h2 className={styles.cardHeading}>{t('ainstall.done.forApps')}</h2>
            <p className={styles.hint}>{t('ainstall.done.forAppsText')}</p>
            <CopyField value={url} />
          </Panel>
        ) : null}
        {inviteUnused ? (
          <div className={styles.note}>
            <span className={styles.noteIcon}>
              <Icon name="user" size={16} />
            </span>
            <span className={styles.noteText}>{t('ainstall.done.inviteUnused')}</span>
            <button type="button" className={styles.linkButton} onClick={(e) => setDialog({ origin: e.currentTarget })}>
              {t('ainstall.done.showInvite')}
            </button>
          </div>
        ) : null}
        {error ? <Verdict tone="warn">{error}</Verdict> : null}
        <div className={styles.finishActions}>
          <Button variant="primary" loading={leaving} loadingLabel={t('ainstall.done.go')} onClick={() => void leave('server')}>
            {t('ainstall.done.go')}
          </Button>
          <Button variant="ghost" disabled={leaving} onClick={() => void leave('all')}>
            {t('ainstall.done.all')}
          </Button>
        </div>
      </div>
      <Dialog
        open={dialog !== null}
        onOpenChange={(open) => !open && setDialog(null)}
        origin={dialog?.origin ?? null}
        title={t('ainstall.done.inviteDialog')}
        closeLabel={t('admin.common.close')}
        size="wide"
      >
        <InviteCard
          id={id}
          onClosed={() => {
            setInviteWaiting(false);
          }}
        />
      </Dialog>
    </section>
  );
}
