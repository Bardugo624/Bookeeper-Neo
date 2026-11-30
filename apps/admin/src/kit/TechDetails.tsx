import { useEffect, useId, useRef, useState } from 'react';
import { Icon } from '@bookeeper/ui/base';
import type { TechLine } from '../bridge/types';
import { useT } from '../shell/i18n';
import styles from './TechDetails.module.css';

/** How many lines stay on screen. */
export const MAX_TECH_LINES = 200;

export interface TechDetailsProps {
  lines: TechLine[];
}

const PREFIX: Record<TechLine['kind'], string> = { cmd: '$ ', out: '', ok: '✓ ', err: '✗ ' };

/** «Dettagli tecnici»: closed at first; the last 200 lines, scrolled to the end as new ones arrive. */
export function TechDetails({ lines }: TechDetailsProps) {
  const t = useT();
  const [open, setOpen] = useState(false);
  const id = useId();
  const log = useRef<HTMLPreElement>(null);
  const shown = lines.length > MAX_TECH_LINES ? lines.slice(-MAX_TECH_LINES) : lines;

  useEffect(() => {
    const el = log.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [open, lines.length]);

  return (
    <div className={styles.wrap}>
      <button type="button" className={styles.toggle} aria-expanded={open} aria-controls={id} onClick={() => setOpen((v) => !v)}>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
        {t('admin.common.technicalDetails')}
      </button>
      {open ? (
        <pre id={id} ref={log} className={styles.log} tabIndex={0} aria-label={t('admin.common.technicalDetails')}>
          {shown.length === 0 ? <span className={styles.empty}>{t('admin.common.noDetails')}</span> : null}
          {shown.map((line, i) => (
            <div key={lines.length - shown.length + i} className={styles.line} data-kind={line.kind}>
              {PREFIX[line.kind]}
              {line.text}
            </div>
          ))}
        </pre>
      ) : null}
    </div>
  );
}
