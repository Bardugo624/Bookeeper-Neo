import { useEffect, useRef, useState } from 'react';
import { Button, Field, Icon, Input } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { useBridge } from '../bridge';
import { asAdminError } from '../bridge/errors';
import type { ApiAccount, OwnerForm, OwnerInvite, ServerId } from '../bridge/types';
import { CopyField, Panel, QrCode } from '../kit';
import { useT } from '../shell/i18n';
import { Frame, Verdict } from './parts';
import { errorText } from './record';
import { OWNER_FIELDS, ownerErrors, type OwnerErrors } from './validate';
import styles from './install.module.css';

/** The invitation of the owner: the QR, the link with «Copia», the note, and «Invia per email». */
export function InviteCard({ id, onClosed }: { id: ServerId; /** The server says `setup_closed`: the library exists. */ onClosed?: () => void }) {
  const t = useT();
  const bridge = useBridge();
  const [invite, setInvite] = useState<OwnerInvite | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    bridge.ownerInvite(id, false).then(
      (v) => alive && setInvite(v),
      (e: unknown) => {
        if (!alive) return;
        if (asAdminError(e).code === 'setup_closed' && onClosed) {
          onClosed();
          setError(t('ainstall.invite.libraryExists'));
        } else setError(errorText(t, e));
      },
    );
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [bridge, id, t]);

  if (error) return <Verdict tone="warn">{error}</Verdict>;
  if (!invite) return <p className={styles.hint}>{t('ainstall.invite.loading')}</p>;

  const mail = () => {
    const subject = encodeURIComponent(t('ainstall.invite.mailSubject'));
    const body = encodeURIComponent(t('ainstall.invite.mailBody', { link: invite.url }));
    void bridge.openExternal(`mailto:?subject=${subject}&body=${body}`);
  };

  return (
    <Panel as="section" className={styles.invite} aria-label={t('ainstall.invite.heading')}>
      <div className={styles.qr}>
        <QrCode text={invite.url} label={t('ainstall.invite.qr')} />
      </div>
      <div className={styles.inviteText}>
        <div>
          <p className={styles.inviteHeading}>{t('ainstall.invite.heading')}</p>
          <CopyField value={invite.url} />
        </div>
        <p className={styles.hint}>{t('ainstall.invite.note')}</p>
        <Button icon="mail" onClick={mail}>
          {t('ainstall.invite.email')}
        </Button>
      </div>
    </Panel>
  );
}

const EMPTY: OwnerForm = { libraryName: '', displayName: '', email: '', password: '' };

interface OwnerDialogProps {
  id: ServerId;
  open: boolean;
  origin: HTMLElement | null;
  onOpenChange(open: boolean): void;
  onCreated(account: ApiAccount): void;
}

/** «Crea l’account qui»: the library, the owner and the password twice. */
function OwnerDialog({ id, open, origin, onOpenChange, onCreated }: OwnerDialogProps) {
  const t = useT();
  const bridge = useBridge();
  const [form, setForm] = useState<OwnerForm>(EMPTY);
  const [repeat, setRepeat] = useState('');
  const [errors, setErrors] = useState<OwnerErrors>({});
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const formRef = useRef<HTMLFormElement>(null);

  // A closed dialog forgets what was written, the password included.
  useEffect(() => {
    if (open) return;
    setForm(EMPTY);
    setRepeat('');
    setErrors({});
    setFailure(null);
  }, [open]);

  const set = (key: keyof OwnerForm) => (e: { target: { value: string } }) => setForm((f) => ({ ...f, [key]: e.target.value }));

  const submit = async () => {
    const found = ownerErrors(t, form, repeat);
    setErrors(found);
    const first = OWNER_FIELDS.find((k) => found[k]);
    if (first) {
      formRef.current?.querySelector<HTMLElement>(`[name="${first}"]`)?.focus();
      return;
    }
    setBusy(true);
    setFailure(null);
    try {
      const account = await bridge.createOwner(id, { ...form, libraryName: form.libraryName.trim(), displayName: form.displayName.trim(), email: form.email.trim() });
      onCreated(account);
    } catch (e) {
      setFailure(errorText(t, e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      origin={origin}
      title={t('ainstall.invite.dialog.title')}
      description={t('ainstall.invite.dialog.text')}
      closeLabel={t('admin.common.close')}
      footer={
        <>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t('admin.common.cancel')}
          </Button>
          <Button variant="primary" type="submit" form="owner-form" loading={busy} loadingLabel={t('ainstall.invite.dialog.creating')}>
            {t('ainstall.invite.dialog.submit')}
          </Button>
        </>
      }
    >
      <form
        id="owner-form"
        ref={formRef}
        className={styles.form}
        noValidate
        onSubmit={(e) => {
          e.preventDefault();
          void submit();
        }}
      >
        <Field label={t('ainstall.invite.dialog.libraryName')} error={errors.libraryName}>
          <Input name="libraryName" value={form.libraryName} autoComplete="off" onChange={set('libraryName')} />
        </Field>
        <Field label={t('ainstall.invite.dialog.displayName')} error={errors.displayName}>
          <Input name="displayName" value={form.displayName} autoComplete="name" onChange={set('displayName')} />
        </Field>
        <Field label={t('ainstall.invite.dialog.email')} error={errors.email}>
          <Input name="email" type="email" value={form.email} autoComplete="email" autoCapitalize="none" spellCheck={false} onChange={set('email')} />
        </Field>
        <Field label={t('ainstall.invite.dialog.password')} error={errors.password}>
          <Input name="password" type="password" value={form.password} autoComplete="new-password" onChange={set('password')} />
        </Field>
        <Field label={t('ainstall.invite.dialog.repeat')} error={errors.repeat}>
          <Input name="repeat" type="password" value={repeat} autoComplete="new-password" onChange={(e) => setRepeat(e.target.value)} />
        </Field>
        {failure ? (
          <p className={styles.error} role="alert">
            {failure}
          </p>
        ) : null}
      </form>
    </Dialog>
  );
}

export interface InviteStepProps {
  id: ServerId;
  /** The account made here, if any. */
  account: ApiAccount | null;
  onCreated(account: ApiAccount): void;
  onDone(): void;
}

/** «Il primo invito»: the invitation of the owner, and the shortcut for who is the owner themselves. */
export function InviteStep({ id, account, onCreated, onDone }: InviteStepProps) {
  const t = useT();
  const [dialog, setDialog] = useState<{ origin: HTMLElement | null } | null>(null);
  return (
    <Frame
      title={t('ainstall.invite.title')}
      sentence={t('ainstall.invite.sentence')}
      size="lg"
      primary={
        <Button variant="primary" onClick={onDone}>
          {t('admin.common.continue')}
        </Button>
      }
    >
      <InviteCard id={id} />
      {account ? (
        <div className={styles.note}>
          <span className={styles.noteIcon}>
            <Icon name="check" size={16} />
          </span>
          <span className={styles.noteText}>{t('ainstall.invite.ownerDone', { library: account.libraryName })}</span>
        </div>
      ) : (
        <div className={styles.note}>
          <span className={styles.noteIcon}>
            <Icon name="userPlus" size={16} />
          </span>
          <span className={styles.noteText}>{t('ainstall.invite.owner')}</span>
          <button type="button" className={styles.linkButton} onClick={(e) => setDialog({ origin: e.currentTarget })}>
            {t('ainstall.invite.ownerAction')}
          </button>
        </div>
      )}
      <p className={styles.hint}>{t('ainstall.invite.later')}</p>
      <OwnerDialog
        id={id}
        open={dialog !== null}
        origin={dialog?.origin ?? null}
        onOpenChange={(open) => !open && setDialog(null)}
        onCreated={(a) => {
          setDialog(null);
          onCreated(a);
        }}
      />
    </Frame>
  );
}
