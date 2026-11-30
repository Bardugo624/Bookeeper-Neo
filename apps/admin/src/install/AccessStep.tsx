import { useEffect, useState } from 'react';
import { Button, Field, Icon, Input } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import type { ServerId, ServerSummary, VpsAuth } from '../bridge/types';
import { CopyField } from '../kit';
import { useT } from '../shell/i18n';
import { Choice, Frame } from './parts';
import { errorText } from './record';
import styles from './install.module.css';

type Method = 'password' | 'thisKey' | 'keyFile';

export interface AccessStepProps {
  id: ServerId;
  server: ServerSummary | null;
  onBack?: () => void;
  onDone(): void;
}

/** «Accesso» (only on a VPS): the three ways in the first time, and the VPS fingerprint the first time it answers. */
export function AccessStep({ id, server, onBack, onDone }: AccessStepProps) {
  const t = useT();
  const bridge = useBridge();
  const [method, setMethod] = useState<Method>('password');
  const [password, setPassword] = useState('');
  const [publicKey, setPublicKey] = useState<string | null>(null);
  const [keyPath, setKeyPath] = useState<string | null>(null);
  const [passphrase, setPassphrase] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<{ fingerprint: string; auth: VpsAuth } | null>(null);

  useEffect(() => {
    if (method !== 'thisKey' || publicKey !== null) return;
    let alive = true;
    bridge.sshPublicKey(id).then(
      (key) => alive && setPublicKey(key),
      (e: unknown) => alive && setError(errorText(t, e)),
    );
    return () => {
      alive = false;
    };
  }, [bridge, id, method, publicKey, t]);

  const authNow = (): VpsAuth | null => {
    if (method === 'password') return password === '' ? null : { kind: 'password', password };
    if (method === 'thisKey') return { kind: 'thisKey' };
    return keyPath ? { kind: 'keyFile', path: keyPath, passphrase: passphrase === '' ? null : passphrase } : null;
  };

  const connect = async (auth: VpsAuth) => {
    setBusy(true);
    setError(null);
    try {
      const result = await bridge.vpsConnect(id, auth);
      if (result.state === 'hostKey') setPending({ fingerprint: result.fingerprint, auth });
      else onDone();
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(false);
    }
  };

  const trust = async () => {
    if (!pending) return;
    const { fingerprint, auth } = pending;
    setBusy(true);
    setError(null);
    try {
      await bridge.vpsTrustHostKey(id, fingerprint);
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
      return;
    }
    setPending(null);
    await connect(auth);
  };

  const pick = async () => {
    try {
      const path = await bridge.pickKeyFile();
      if (path) setKeyPath(path);
    } catch (e) {
      setError(errorText(t, e));
    }
  };

  const auth = authNow();
  const action = method === 'thisKey' ? t('ainstall.access.thisKey.action') : t('admin.common.continue');
  return (
    <Frame
      title={t('ainstall.access.title')}
      sentence={t('ainstall.access.sentence')}
      onBack={onBack}
      primary={
        <Button
          variant="primary"
          disabled={auth === null || pending !== null}
          loading={busy && pending === null}
          loadingLabel={t('ainstall.access.trying')}
          onClick={() => auth && void connect(auth)}
        >
          {action}
        </Button>
      }
    >
      <fieldset className={styles.choices} aria-label={t('ainstall.access.choiceLabel')}>
        <Choice
          name="method"
          checked={method === 'password'}
          onSelect={() => setMethod('password')}
          title={t('ainstall.access.password.title')}
          description={t('ainstall.access.password.text')}
        >
          <Field label={t('ainstall.access.password.label', { user: server?.vps?.user ?? 'root' })}>
            <Input type="password" autoComplete="off" value={password} onChange={(e) => setPassword(e.target.value)} />
          </Field>
        </Choice>
        <Choice
          name="method"
          checked={method === 'thisKey'}
          onSelect={() => setMethod('thisKey')}
          title={t('ainstall.access.thisKey.title')}
          description={t('ainstall.access.thisKey.text')}
        >
          {publicKey ? <CopyField label={t('ainstall.access.thisKey.label')} value={publicKey} /> : null}
        </Choice>
        <Choice
          name="method"
          checked={method === 'keyFile'}
          onSelect={() => setMethod('keyFile')}
          title={t('ainstall.access.keyFile.title')}
          description={t('ainstall.access.keyFile.text')}
        >
          <div className={styles.actions}>
            <Button onClick={() => void pick()}>{keyPath ? t('ainstall.access.keyFile.change') : t('ainstall.access.keyFile.pick')}</Button>
            <span className={styles.hint}>{keyPath ?? t('ainstall.access.keyFile.none')}</span>
          </div>
          <Field label={t('ainstall.access.keyFile.passphrase')}>
            <Input type="password" autoComplete="off" value={passphrase} onChange={(e) => setPassphrase(e.target.value)} />
          </Field>
        </Choice>
      </fieldset>
      {pending ? (
        <div className={styles.problem} role="group" aria-label={t('ainstall.access.hostKey.title')}>
          <p className={styles.problemTitle}>{t('ainstall.access.hostKey.title')}</p>
          <p className={styles.mono}>{pending.fingerprint}</p>
          <p className={styles.problemText}>{t('ainstall.access.hostKey.text')}</p>
          <div className={styles.actions}>
            <Button variant="primary" loading={busy} loadingLabel={t('ainstall.access.trying')} onClick={() => void trust()}>
              {t('ainstall.access.hostKey.trust')}
            </Button>
          </div>
        </div>
      ) : null}
      {error ? (
        <p className={styles.error} role="alert">
          <Icon name="alert" size={14} /> {error}
        </p>
      ) : null}
    </Frame>
  );
}
