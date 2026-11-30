import { useState } from 'react';
import { Button, Field, Icon, Input } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import type { ServerId } from '../bridge/types';
import { useT } from '../shell/i18n';
import { Frame, Verdict } from './parts';
import { errorText } from './record';
import styles from './install.module.css';

export const GOOGLE_KEY_GUIDE = 'https://developers.google.com/books/docs/v1/using#APIKey';

type Phase = 'idle' | 'saved' | 'quota' | 'invalid' | 'unreachable' | 'notConfigured';

export interface SourcesStepProps {
  id: ServerId;
  onDone(): void;
}

/** «Fonti»: the optional key of Google Books, tried on the server and saved only when Google answers well. */
export function SourcesStep({ id, onDone }: SourcesStepProps) {
  const t = useT();
  const bridge = useBridge();
  const [key, setKey] = useState('');
  const [phase, setPhase] = useState<Phase>('idle');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const save = async (force: boolean) => {
    setBusy(true);
    setError(null);
    try {
      const result = await bridge.googleKeySave(id, key.trim(), force);
      if (result.saved) setPhase(result.status === 'quota' ? 'quota' : 'saved');
      else if (result.status === 'invalid_key') setPhase('invalid');
      else if (result.status === 'unreachable') setPhase('unreachable');
      else setPhase('notConfigured');
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(false);
    }
  };

  const saved = phase === 'saved' || phase === 'quota';
  return (
    <Frame
      title={t('ainstall.sources.title')}
      sentence={t('ainstall.sources.sentence')}
      primary={
        saved ? (
          <Button variant="primary" onClick={onDone}>
            {t('admin.common.continue')}
          </Button>
        ) : (
          <>
            <Button variant="ghost" onClick={onDone}>
              {t('ainstall.sources.skip')}
            </Button>
            <Button
              variant="primary"
              disabled={key.trim() === ''}
              loading={busy}
              loadingLabel={t('ainstall.sources.saving')}
              onClick={() => void save(false)}
            >
              {t('ainstall.sources.save')}
            </Button>
          </>
        )
      }
    >
      <Field label={t('ainstall.sources.key')}>
        <Input
          type="password"
          value={key}
          autoComplete="off"
          spellCheck={false}
          readOnly={saved}
          onChange={(e) => {
            setKey(e.target.value);
            setPhase('idle');
          }}
        />
      </Field>
      <div aria-live="polite" className={styles.below}>
        {phase === 'saved' ? <Verdict tone="ok">{t('ainstall.sources.saved')}</Verdict> : null}
        {phase === 'quota' ? <Verdict tone="ok">{t('ainstall.sources.quota')}</Verdict> : null}
        {phase === 'invalid' ? <Verdict tone="warn">{t('ainstall.sources.invalid')}</Verdict> : null}
        {phase === 'notConfigured' ? <Verdict tone="warn">{t('ainstall.sources.notConfigured')}</Verdict> : null}
        {phase === 'unreachable' ? (
          <>
            <Verdict tone="warn">{t('ainstall.sources.unreachable')}</Verdict>
            <div className={styles.actions}>
              <Button variant="primary" loading={busy} loadingLabel={t('ainstall.sources.saving')} onClick={() => void save(true)}>
                {t('ainstall.sources.saveAnyway')}
              </Button>
              <Button onClick={() => setPhase('idle')}>{t('ainstall.sources.dontSave')}</Button>
            </div>
          </>
        ) : null}
        {error ? (
          <p className={styles.error} role="alert">
            <Icon name="alert" size={14} /> {error}
          </p>
        ) : null}
      </div>
      <div>
        <button type="button" className={styles.linkButton} onClick={() => void bridge.openExternal(GOOGLE_KEY_GUIDE)}>
          {t('ainstall.sources.help')}
        </button>
      </div>
    </Frame>
  );
}
