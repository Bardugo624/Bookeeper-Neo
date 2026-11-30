import { useState, type FormEvent } from 'react';
import { Button, Field, Input } from '@bookeeper/ui/base';
import { PillTabs } from '@bookeeper/ui/overlays';
import { asAdminError, useBridge, useServers, type LibraryRef } from '../../../bridge';
import { Panel, SectionTitle } from '../../../kit';
import { useT } from '../../../shell/i18n';
import styles from './SignIn.module.css';

export interface SignInProps {
  id: string;
  /** A sentence above the form: the session has expired. */
  notice?: string | null;
  /** Called after the account is in; the lists are read again by the caller. */
  onSignedIn(): void;
}

type Way = 'login' | 'pair';

/** «Per vedere le persone entra con il tuo account»: with email and password, or with a pairing code. */
export function SignIn({ id, notice, onSignedIn }: SignInProps) {
  const t = useT();
  const bridge = useBridge();
  const { reload } = useServers();
  const [way, setWay] = useState<Way>('login');
  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [code, setCode] = useState('');
  const [libraries, setLibraries] = useState<LibraryRef[] | null>(null);
  const [library, setLibrary] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function done() {
    await reload();
    onSignedIn();
  }

  async function run(body: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await body();
    } catch (e) {
      setError(t(`admin.errors.${asAdminError(e).code}`));
    } finally {
      setBusy(false);
    }
  }

  const login = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      let chosen: string | null = library || null;
      if (libraries === null) {
        const found = await bridge.apiLibraries(id, email.trim(), password);
        if (found.length > 1) {
          setLibraries(found);
          setLibrary(found[0]!.id);
          return;
        }
        chosen = found[0]?.id ?? null;
      }
      await bridge.apiLogin(id, email.trim(), password, chosen);
      await done();
    });
  };

  const pair = (e: FormEvent) => {
    e.preventDefault();
    void run(async () => {
      await bridge.apiPair(id, code.trim());
      await done();
    });
  };

  const changeWay = (next: string) => {
    setWay(next as Way);
    setError(null);
  };

  return (
    <Panel as="section" className={styles.card}>
      <SectionTitle>{t('apeople.signin.title')}</SectionTitle>
      <p className={styles.text}>{t('apeople.signin.text')}</p>
      {notice ? (
        <p className={styles.notice} role="status">
          {notice}
        </p>
      ) : null}
      <PillTabs
        label={t('apeople.signin.tabs')}
        value={way}
        onChange={changeWay}
        items={[
          { id: 'login', label: t('apeople.signin.login') },
          { id: 'pair', label: t('apeople.signin.pair') },
        ]}
      />
      {way === 'login' ? (
        <form className={styles.form} onSubmit={login} role="tabpanel" aria-label={t('apeople.signin.login')}>
          <Field label={t('apeople.signin.email')}>
            <Input type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} disabled={libraries !== null} required />
          </Field>
          <Field label={t('apeople.signin.password')}>
            <Input type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} disabled={libraries !== null} required />
          </Field>
          {libraries ? (
            <fieldset className={styles.which}>
              <legend>{t('apeople.signin.which')}</legend>
              {libraries.map((l) => (
                <label key={l.id} className={styles.choice}>
                  <input type="radio" name="library" value={l.id} checked={library === l.id} onChange={() => setLibrary(l.id)} />
                  {l.name}
                </label>
              ))}
            </fieldset>
          ) : null}
          {error ? (
            <p className={styles.error} role="alert">
              {error}
            </p>
          ) : null}
          <div className={styles.actions}>
            <Button type="submit" variant="primary" loading={busy} loadingLabel={t('apeople.signin.working')}>
              {libraries ? t('apeople.signin.submit') : t('apeople.signin.next')}
            </Button>
          </div>
        </form>
      ) : (
        <form className={styles.form} onSubmit={pair} role="tabpanel" aria-label={t('apeople.signin.pair')}>
          <p className={styles.text}>{t('apeople.signin.pairText')}</p>
          <Field label={t('apeople.signin.code')}>
            <Input value={code} onChange={(e) => setCode(e.target.value)} autoComplete="off" spellCheck={false} required />
          </Field>
          {error ? (
            <p className={styles.error} role="alert">
              {error}
            </p>
          ) : null}
          <div className={styles.actions}>
            <Button type="submit" variant="primary" loading={busy} loadingLabel={t('apeople.signin.working')}>
              {t('apeople.signin.pairSubmit')}
            </Button>
          </div>
        </form>
      )}
    </Panel>
  );
}
