import { useState } from 'react';
import { Outlet } from 'react-router';
import { SettingsDialog } from './SettingsDialog';
import { TitleBar } from './TitleBar';
import styles from './Shell.module.css';

/** The title bar over the page; the Settings open from the bar. */
export function Shell() {
  const [settings, setSettings] = useState<{ origin: HTMLElement | null } | null>(null);
  return (
    <div className={styles.shell}>
      <TitleBar onOpenSettings={(origin) => setSettings({ origin })} />
      <main className={styles.content}>
        <Outlet />
      </main>
      <SettingsDialog
        open={settings !== null}
        onOpenChange={(open) => !open && setSettings(null)}
        origin={settings?.origin}
      />
    </div>
  );
}
