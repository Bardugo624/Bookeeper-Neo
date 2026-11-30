import { useEffect, useState } from 'react';
import { Button } from '@bookeeper/ui/base';
import { useBridge, type OwnerInvite } from '../../../bridge';
import { CopyField, Panel, QrCode, SectionTitle } from '../../../kit';
import { useT } from '../../../shell/i18n';
import styles from './OwnerInviteCard.module.css';

/**
 * The first invite, while the library doesn't exist. When the server answers `setup_closed` (or anything else)
 * there is nothing to show, and the card isn't there.
 */
export function OwnerInviteCard({ id }: { id: string }) {
  const t = useT();
  const bridge = useBridge();
  const [invite, setInvite] = useState<OwnerInvite | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let alive = true;
    bridge.ownerInvite(id, false).then(
      (v) => alive && setInvite(v),
      () => alive && setInvite(null),
    );
    return () => {
      alive = false;
    };
  }, [bridge, id]);

  if (!invite || !invite.url) return null;

  async function renew() {
    setBusy(true);
    try {
      setInvite(await bridge.ownerInvite(id, true));
    } catch {
      // The old invite stays on screen.
    } finally {
      setBusy(false);
    }
  }

  const mail = `mailto:?subject=${encodeURIComponent(t('apeople.owner.emailSubject'))}&body=${encodeURIComponent(t('apeople.owner.emailBody', { link: invite.url }))}`;

  return (
    <Panel as="section" className={styles.card}>
      <div className={styles.qr}>
        <QrCode text={invite.url} label={t('apeople.owner.qr')} />
      </div>
      <div className={styles.body}>
        <SectionTitle>{t('apeople.owner.title')}</SectionTitle>
        <p className={styles.text}>{t('apeople.owner.text')}</p>
        <CopyField value={invite.url} label={t('apeople.owner.link')} />
        <div className={styles.actions}>
          <Button variant="secondary" onClick={() => void bridge.openExternal(mail).catch(() => undefined)}>
            {t('apeople.owner.email')}
          </Button>
          <Button variant="ghost" loading={busy} loadingLabel={t('apeople.owner.renew')} onClick={() => void renew()}>
            {t('apeople.owner.renew')}
          </Button>
        </div>
      </div>
    </Panel>
  );
}
