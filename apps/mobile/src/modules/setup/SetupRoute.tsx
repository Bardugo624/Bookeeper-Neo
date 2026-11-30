import { useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { Button, EmptyState } from '@bookeeper/ui/base';
import { useT } from '../../app/i18n';
import { Screen } from '../../kit';
import { useSession } from '../../session';
import { SetupPage } from './SetupPage';
import { AFTER_SETUP } from './useSetup';
import styles from './Setup.module.css';

/** `/setup?code=…`: the first invitation of a server, opened on the phone. */
export function SetupRoute() {
  const t = useT();
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const code = (params.get('code') ?? '').trim();
  // Decided once on arrival: the session turning `ready` after setup must not swap the page.
  const [opened] = useState(() => useSession.getState().status === 'ready');
  const library = useSession((s) => s.me?.library.name);
  if (!code) {
    return (
      <Screen title={t('msetup.none.title')}>
        <EmptyState icon="phone" title={t('msetup.none.title')} text={t('msetup.none.text')} />
      </Screen>
    );
  }
  if (opened) {
    return (
      <Screen title={t('msetup.already.title')}>
        <EmptyState
          icon="phone"
          title={t('msetup.already.title')}
          text={library ? t('msetup.already.text', { library }) : t('msetup.already.textUnknown')}
          action={
            <div className={styles.actions}>
              <Button variant="primary" onClick={() => navigate(AFTER_SETUP, { replace: true })}>
                {t('msetup.already.keep')}
              </Button>
            </div>
          }
        />
      </Screen>
    );
  }
  return <SetupPage code={code} />;
}
