import { useState, type FormEvent } from 'react';
import { Button, Field, Input } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { asAdminError, useBridge, type CreatedInvite, type InviteRole, type Role } from '../../../bridge';
import { CopyField, QrCode } from '../../../kit';
import { formatDate } from '../../../list/format';
import { useLocale, useT } from '../../../shell/i18n';
import { assignableRoles, INVITE_DAYS_DEFAULT, INVITE_DAYS_MAX, INVITE_DAYS_MIN } from './model';
import styles from './InviteDialog.module.css';

export interface InviteDialogProps {
  id: string;
  /** The role of the account: only an owner can invite an admin. */
  actor: Role;
  /** Called on every way out of the dialog, so the list can be read again. */
  onClose(): void;
  /** The session expired while creating. */
  onExpired(): void;
}

/** Mounted only while open: the choices first, then the link, the QR and the code, shown once. */
export function InviteDialog({ id, actor, onClose, onExpired }: InviteDialogProps) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const roles = assignableRoles(actor);
  const [role, setRole] = useState<InviteRole>(roles.includes('member') ? 'member' : (roles[0] ?? 'member'));
  const [days, setDays] = useState(String(INVITE_DAYS_DEFAULT));
  const [created, setCreated] = useState<CreatedInvite | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const count = Number(days);
  const valid = Number.isInteger(count) && count >= INVITE_DAYS_MIN && count <= INVITE_DAYS_MAX;

  async function create(e: FormEvent) {
    e.preventDefault();
    if (!valid) {
      setError(t('apeople.people.invited.daysInvalid'));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      setCreated(await bridge.inviteCreate(id, role, count));
    } catch (err) {
      const code = asAdminError(err).code;
      if (code === 'api_session_expired') {
        onExpired();
        return;
      }
      setError(t(`admin.errors.${code}`));
    } finally {
      setBusy(false);
    }
  }

  const common = { open: true, onOpenChange: (open: boolean) => !open && onClose(), closeLabel: t('admin.common.close') };

  if (created) {
    return (
      <Dialog
        {...common}
        title={t('apeople.people.invited.doneTitle', { role: t(`admin.roles.${created.role}`) })}
        description={t('apeople.people.invited.expires', { date: formatDate(locale, created.expiresAt) })}
        footer={
          <Button variant="primary" onClick={onClose}>
            {t('apeople.people.invited.done')}
          </Button>
        }
      >
        <div className={styles.body}>
          <div className={styles.qr}>
            <QrCode text={created.link} label={t('apeople.people.invited.qr')} />
          </div>
          <div className={styles.fields}>
            <CopyField value={created.link} label={t('apeople.people.invited.link')} />
            <CopyField value={created.code} label={t('apeople.people.invited.code')} />
            <p className={styles.once}>{t('apeople.people.invited.once')}</p>
          </div>
        </div>
      </Dialog>
    );
  }

  return (
    <Dialog
      {...common}
      title={t('apeople.people.invited.title')}
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            {t('apeople.people.cancel')}
          </Button>
          <Button type="submit" form="invite-form" variant="primary" loading={busy} loadingLabel={t('apeople.people.invited.creating')}>
            {t('apeople.people.invited.create')}
          </Button>
        </>
      }
    >
      <form id="invite-form" className={styles.form} onSubmit={(e) => void create(e)}>
        <fieldset className={styles.roles}>
          <legend>{t('apeople.people.invited.role')}</legend>
          {roles.map((r) => (
            <label key={r} className={styles.choice}>
              <input type="radio" name="role" value={r} checked={role === r} onChange={() => setRole(r)} />
              {t(`admin.roles.${r}`)}
            </label>
          ))}
        </fieldset>
        <Field label={t('apeople.people.invited.days')} description={t('apeople.people.invited.daysHint')} error={error ?? undefined}>
          <Input
            type="number"
            inputMode="numeric"
            min={INVITE_DAYS_MIN}
            max={INVITE_DAYS_MAX}
            value={days}
            onChange={(e) => setDays(e.target.value)}
          />
        </Field>
      </form>
    </Dialog>
  );
}
