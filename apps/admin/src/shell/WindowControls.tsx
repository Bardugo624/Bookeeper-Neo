import { useEffect, useState } from 'react';
import { IconButton } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import { useT } from './i18n';
import styles from './WindowControls.module.css';

/** Tracks whether the native window is maximized. */
export function useMaximized(): boolean {
  const bridge = useBridge();
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    let alive = true;
    const refresh = () =>
      bridge.isMaximized().then(
        (v) => alive && setMaximized(v),
        () => undefined,
      );
    void refresh();
    let off: (() => void) | undefined;
    bridge.onResized(refresh).then(
      (fn) => {
        if (alive) off = fn;
        else fn();
      },
      () => undefined,
    );
    return () => {
      alive = false;
      off?.();
    };
  }, [bridge]);
  return maximized;
}

/** Minimise, maximise/restore and close of the native window. */
export function WindowControls() {
  const t = useT();
  const bridge = useBridge();
  const maximized = useMaximized();
  return (
    <div className={styles.controls}>
      <IconButton size="sm" icon="minimize" label={t('admin.window.minimize')} onClick={() => void bridge.minimize()} />
      <IconButton
        size="sm"
        icon={maximized ? 'restore' : 'maximize'}
        label={t(maximized ? 'admin.window.restore' : 'admin.window.maximize')}
        onClick={() => void bridge.toggleMaximize()}
      />
      <IconButton size="sm" icon="close" label={t('admin.window.close')} onClick={() => void bridge.close()} />
    </div>
  );
}
