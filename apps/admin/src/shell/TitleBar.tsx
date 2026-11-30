import { useMatch } from 'react-router';
import { Icon } from '@bookeeper/ui/base';
import { WindowControls } from './WindowControls';
import { useT } from './i18n';
import mark from './mark.png';
import styles from './TitleBar.module.css';

export interface TitleBarProps {
  onOpenSettings(trigger: HTMLElement): void;
}

/** The frameless window's bar: the brand outside a server's pages, «Impostazioni», the window controls. */
export function TitleBar({ onOpenSettings }: TitleBarProps) {
  const t = useT();
  const inServer = useMatch('/server/*') !== null;
  return (
    <div className={styles.bar} data-tauri-drag-region>
      <div className={styles.brand}>
        {inServer ? null : (
          <>
            <img className={styles.mark} src={mark} alt="" width={18} height={18} />
            <span className={styles.word}>{t('admin.shell.title')}</span>
          </>
        )}
      </div>
      <div className={styles.right}>
        <button type="button" className={styles.settings} onClick={(e) => onOpenSettings(e.currentTarget)}>
          <Icon name="settings" size={14} />
          {t('admin.shell.settings')}
        </button>
        <WindowControls />
      </div>
    </div>
  );
}
