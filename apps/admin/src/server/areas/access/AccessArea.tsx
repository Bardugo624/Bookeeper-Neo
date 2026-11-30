import { useCallback, useEffect, useState } from 'react';
import { useNavigate } from 'react-router';
import { Button, Field, Input } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { asAdminError, useBridge, useServers, type AccessInfo, type StepId } from '../../../bridge';
import { PageTitle, Panel, SectionTitle } from '../../../kit';
import { formatDate } from '../../../list/format';
import { useLocale, useT } from '../../../shell/i18n';
import { LockGlyph } from '../people/glyphs';
import { useCurrentServer } from '../people/useServer';
import styles from './AccessArea.module.css';
import { OpDialog } from './OpDialog';

const ROTATE_STEPS: StepId[] = ['generate', 'addKey', 'testKey', 'removeKey'];

/** «SHA256:q3Vb…T0w»: the start and the end of a fingerprint. */
export function shortFingerprint(fp: string): string {
  return fp.length > 18 ? `${fp.slice(0, 11)}…${fp.slice(-3)}` : fp;
}

type Modal = 'password' | 'passphrase' | 'rotate' | 'logout' | null;

/** Accesso: how Admin gets into the VPS, and the account it uses on the server's API. */
export function AccessArea() {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const navigate = useNavigate();
  const { reload, check } = useServers();
  const { id, server } = useCurrentServer();
  const [info, setInfo] = useState<AccessInfo | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [modal, setModal] = useState<Modal>(null);
  const [password, setPassword] = useState('');
  const [keyPath, setKeyPath] = useState<string | null>(null);
  const [passphrase, setPassphrase] = useState('');
  const [passphraseError, setPassphraseError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    try {
      setInfo(await bridge.accessInfo(id));
      setError(null);
    } catch (e) {
      setError(t(`admin.errors.${asAdminError(e).code}`));
    }
  }, [bridge, id, t]);

  useEffect(() => {
    void load();
  }, [load]);

  /** After something changed on the machine: the facts and the status are read again. */
  const refresh = useCallback(async () => {
    await load();
    await check(id);
  }, [load, check, id]);

  if (!server) return <PageTitle title={t('apeople.access.title')} />;
  const home = server.place === 'local';
  const account = server.account;

  async function chooseOtherKey() {
    setError(null);
    let path: string | null;
    try {
      path = await bridge.pickKeyFile();
    } catch (e) {
      setError(t(`admin.errors.${asAdminError(e).code}`));
      return;
    }
    if (!path) return;
    setKeyPath(path);
    setPassphrase('');
    setPassphraseError(null);
    await tryKeyFile(path, null);
  }

  async function tryKeyFile(path: string, phrase: string | null) {
    setBusy(true);
    try {
      await bridge.sshUseKeyFile(id, path, phrase);
      setModal(null);
      setPassphrase('');
      setPassphraseError(null);
      await refresh();
    } catch (e) {
      const code = asAdminError(e).code;
      if (code === 'ssh_key_passphrase') {
        // A phrase that was already tried is wrong: the sentence goes in the dialog, under the field.
        setPassphraseError(phrase !== null ? t('admin.errors.ssh_key_passphrase') : null);
        setModal('passphrase');
      } else {
        setModal(null);
        setError(t(`admin.errors.${code}`));
      }
    } finally {
      setBusy(false);
    }
  }

  async function logout() {
    setBusy(true);
    try {
      await bridge.apiLogout(id);
      setModal(null);
      await reload();
      await load();
    } catch (e) {
      setModal(null);
      setError(t(`admin.errors.${asAdminError(e).code}`));
    } finally {
      setBusy(false);
    }
  }

  const vps = home ? null : (info?.vps ?? null);
  const keyValue = info?.keyFingerprint
    ? t('apeople.access.thisKeyValue', { algo: info.keyAlgo ?? '', fingerprint: shortFingerprint(info.keyFingerprint) }).trim()
    : t('apeople.access.noKey');
  const hostValue = info?.hostKey
    ? t('apeople.access.hostKeyValue', { fingerprint: shortFingerprint(info.hostKey.fingerprint), date: formatDate(locale, info.hostKey.seenAt) })
    : t('apeople.access.noHostKey');

  return (
    <section className={styles.page}>
      <PageTitle title={t('apeople.access.title')} subtitle={t(home ? 'apeople.access.subtitle.local' : 'apeople.access.subtitle.vps')} />

      {error ? (
        <p className={styles.error} role="alert">
          {error}
        </p>
      ) : null}

      {!home && info?.refused ? (
        <Panel as="section" className={styles.refused}>
          <span className={styles.lock}>
            <LockGlyph />
          </span>
          <div className={styles.refusedBody}>
            <h2 className={styles.refusedTitle}>{t('apeople.access.refused.title')}</h2>
            <p className={styles.refusedText}>{t('apeople.access.refused.text')}</p>
            <div className={styles.actions}>
              <Button variant="primary" onClick={() => setModal('password')}>
                {t('apeople.access.refused.password')}
              </Button>
              <Button variant="ghost" onClick={() => void chooseOtherKey()}>
                {t('apeople.access.refused.otherKey')}
              </Button>
            </div>
          </div>
        </Panel>
      ) : null}

      {vps && info ? (
        <section className={styles.group}>
          <SectionTitle>{t('apeople.access.link')}</SectionTitle>
          <Panel as="div" className={styles.rows}>
            <dl className={styles.facts}>
              <div className={styles.fact}>
                <dt>{t('apeople.access.address')}</dt>
                <dd className={styles.mono}>{t('apeople.access.addressValue', { user: vps.user, host: vps.host, port: vps.port })}</dd>
              </div>
              <div className={styles.fact}>
                <dt>{t('apeople.access.thisKey')}</dt>
                <dd className={styles.mono} title={info.keyFingerprint ?? undefined}>
                  {keyValue}
                </dd>
              </div>
              <div className={styles.fact}>
                <dt>{t('apeople.access.hostKey')}</dt>
                <dd className={styles.mono} title={info.hostKey?.fingerprint}>
                  {hostValue}
                </dd>
              </div>
            </dl>
          </Panel>
          <div className={styles.actions}>
            <Button variant="secondary" onClick={() => setModal('rotate')}>
              {t('apeople.access.rotate')}
            </Button>
          </div>
        </section>
      ) : null}

      <section className={styles.group}>
        <SectionTitle>{t('apeople.access.account')}</SectionTitle>
        <Panel as="div" className={styles.account}>
          <p className={styles.accountText}>
            {account
              ? t('apeople.access.signedInAs', { name: account.displayName, role: t(`admin.roles.${account.role}`) })
              : t('apeople.access.signedOut')}
          </p>
          {account ? (
            <Button variant="secondary" onClick={() => setModal('logout')}>
              {t('apeople.access.logout')}
            </Button>
          ) : (
            <Button variant="primary" onClick={() => void navigate(`/server/${encodeURIComponent(id)}/people`)}>
              {t('apeople.access.signIn')}
            </Button>
          )}
        </Panel>
      </section>

      {modal === 'password' ? (
        <OpDialog
          id={id}
          title={t('apeople.access.reinstallTitle')}
          description={t('apeople.access.reinstallText')}
          runLabel={t('apeople.access.reinstallRun')}
          doneText={t('apeople.access.reinstallDone')}
          canRun={password.length > 0}
          run={() => bridge.sshReinstallKey(id, password)}
          onClose={(changed) => {
            setModal(null);
            setPassword('');
            if (changed) void refresh();
          }}
        >
          <Field label={t('apeople.access.password')}>
            <Input type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} />
          </Field>
        </OpDialog>
      ) : null}

      {modal === 'rotate' ? (
        <OpDialog
          id={id}
          title={t('apeople.access.rotateTitle')}
          description={t('apeople.access.rotateText')}
          expected={ROTATE_STEPS}
          runLabel={t('apeople.access.rotateRun')}
          doneText={t('apeople.access.rotateDone')}
          run={() => bridge.sshRotateKey(id)}
          onClose={(changed) => {
            setModal(null);
            if (changed) void refresh();
          }}
        />
      ) : null}

      <Dialog
        open={modal === 'passphrase'}
        onOpenChange={(open) => !open && setModal(null)}
        title={t('apeople.access.passphraseTitle')}
        description={t('apeople.access.passphraseText')}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" onClick={() => setModal(null)}>
              {t('admin.common.cancel')}
            </Button>
            <Button
              variant="primary"
              loading={busy}
              loadingLabel={t('apeople.access.passphraseRun')}
              disabled={passphrase.length === 0 || keyPath === null}
              onClick={() => keyPath && void tryKeyFile(keyPath, passphrase)}
            >
              {t('apeople.access.passphraseRun')}
            </Button>
          </>
        }
      >
        <Field label={t('apeople.access.passphrase')} error={passphraseError ?? undefined}>
          <Input type="password" autoComplete="off" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
        </Field>
      </Dialog>

      <Dialog
        open={modal === 'logout'}
        onOpenChange={(open) => !open && setModal(null)}
        title={t('apeople.access.logoutTitle')}
        description={t('apeople.access.logoutText')}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" onClick={() => setModal(null)}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="primary" loading={busy} loadingLabel={t('apeople.access.logout')} onClick={() => void logout()}>
              {t('apeople.access.logout')}
            </Button>
          </>
        }
      />
    </section>
  );
}
