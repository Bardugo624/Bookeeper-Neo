import { useEffect, useRef, useState } from 'react';
import { Button } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import { useT } from '../shell/i18n';
import styles from './CopyField.module.css';

/** How long «Copiata» stays. */
export const COPIED_MS = 2000;

export interface CopyFieldProps {
  value: string;
  label?: string;
  /** `lg` is for the owner's setup code. */
  size?: 'md' | 'lg';
}

/** A value in monospace and «Copia»; then «Copiata» for 2 seconds. */
export function CopyField({ value, label, size = 'md' }: CopyFieldProps) {
  const t = useT();
  const bridge = useBridge();
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const copy = async () => {
    try {
      await bridge.copyText(value);
    } catch {
      return;
    }
    setCopied(true);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setCopied(false), COPIED_MS);
  };

  return (
    <div className={styles.field} data-size={size}>
      {label ? <span className={styles.label}>{label}</span> : null}
      <div className={styles.row}>
        <code className={styles.value} aria-label={label} title={value}>
          {value}
        </code>
        <Button variant="ghost" size="sm" icon={copied ? 'check' : 'file'} onClick={() => void copy()} aria-live="polite">
          {copied ? t('admin.common.copied') : t('admin.common.copy')}
        </Button>
      </div>
    </div>
  );
}
