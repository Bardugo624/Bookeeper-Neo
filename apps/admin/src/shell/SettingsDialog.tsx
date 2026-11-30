import { useState } from 'react';
import { Button, Field } from '@bookeeper/ui/base';
import { Dialog, Select } from '@bookeeper/ui/overlays';
import { useAppInfo, useBridge } from '../bridge';
import type { AppUpdate } from '../bridge/types';
import { useT } from './i18n';
import { CHANNEL_CHOICES, LOCALE_CHOICES, THEME_CHOICES, channelPref, localePref, themePref } from './prefs';
import styles from './SettingsDialog.module.css';

type UpdateState =
  | { kind: 'idle' }
  | { kind: 'checking' }
  | { kind: 'none' }
  | { kind: 'found'; update: AppUpdate }
  | { kind: 'installing'; update: AppUpdate }
  | { kind: 'failed' };

export interface SettingsDialogProps {
  open: boolean;
  onOpenChange(open: boolean): void;
  origin?: HTMLElement | null;
}

/** Language, theme, the channel of Admin's own updates, «Cerca aggiornamenti» and the version. */
export function SettingsDialog({ open, onOpenChange, origin }: SettingsDialogProps) {
  const t = useT();
  const bridge = useBridge();
  const info = useAppInfo();
  const [locale, setLocale] = localePref.use();
  const [theme, setTheme] = themePref.use();
  const [channel, setChannel] = channelPref.use();
  const [update, setUpdate] = useState<UpdateState>({ kind: 'idle' });

  const options = (group: string, values: readonly string[]) =>
    values.map((value) => ({ value, label: t(`admin.settings.${group}.${value}`) }));

  const check = async () => {
    setUpdate({ kind: 'checking' });
    try {
      const found = await bridge.appUpdateCheck(channel);
      setUpdate(found ? { kind: 'found', update: found } : { kind: 'none' });
    } catch {
      setUpdate({ kind: 'failed' });
    }
  };

  const install = async (found: AppUpdate) => {
    setUpdate({ kind: 'installing', update: found });
    try {
      await bridge.appUpdateInstall();
    } catch {
      setUpdate({ kind: 'failed' });
    }
  };

  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t('admin.settings.title')}
      closeLabel={t('admin.common.close')}
      origin={origin}
    >
      <div className={styles.body}>
        <Field label={t('admin.settings.language.label')}>
          <Select
            className={styles.select}
            options={options('language', LOCALE_CHOICES)}
            value={locale}
            onValueChange={(v) => setLocale(v as (typeof LOCALE_CHOICES)[number])}
          />
        </Field>
        <Field label={t('admin.settings.theme.label')}>
          <Select
            className={styles.select}
            options={options('theme', THEME_CHOICES)}
            value={theme}
            onValueChange={(v) => setTheme(v as (typeof THEME_CHOICES)[number])}
          />
        </Field>
        <section className={styles.updates} aria-label={t('admin.settings.updates.title')}>
          <Field label={t('admin.settings.channel.label')} description={t('admin.settings.channel.hint')}>
            <Select
              className={styles.select}
              options={options('channel', CHANNEL_CHOICES)}
              value={channel}
              onValueChange={(v) => {
                setChannel(v as (typeof CHANNEL_CHOICES)[number]);
                setUpdate({ kind: 'idle' });
              }}
            />
          </Field>
          <div className={styles.actions}>
            <Button
              loading={update.kind === 'checking'}
              loadingLabel={t('admin.settings.updates.checking')}
              onClick={() => void check()}
              disabled={update.kind === 'installing'}
            >
              {t('admin.settings.updates.check')}
            </Button>
            {update.kind === 'found' || update.kind === 'installing' ? (
              <Button
                variant="primary"
                loading={update.kind === 'installing'}
                loadingLabel={t('admin.settings.updates.installing')}
                onClick={() => void install(update.update)}
              >
                {t('admin.settings.updates.install')}
              </Button>
            ) : null}
          </div>
          <div aria-live="polite">
            {update.kind === 'none' ? <p className={styles.note}>{t('admin.settings.updates.none')}</p> : null}
            {update.kind === 'found' || update.kind === 'installing' ? (
              <p className={styles.note}>{t('admin.settings.updates.found', { version: update.update.version })}</p>
            ) : null}
            {update.kind === 'failed' ? <p className={styles.warn}>{t('admin.settings.updates.failed')}</p> : null}
          </div>
        </section>
        {info ? <p className={styles.version}>{t('admin.settings.version', { version: info.version })}</p> : null}
      </div>
    </Dialog>
  );
}
