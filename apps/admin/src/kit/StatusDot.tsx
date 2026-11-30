import type { Tone } from '../bridge/types';
import styles from './StatusDot.module.css';

export interface StatusDotProps {
  tone: Tone;
  /** Spoken name. Without one the dot is decoration: the sentence beside it says the state. */
  label?: string;
}

/** The state of a server: green, amber, working (accent with a halo) or empty. Never red. */
export function StatusDot({ tone, label }: StatusDotProps) {
  return (
    <span
      className={styles.dot}
      data-tone={tone}
      {...(label ? { role: 'img', 'aria-label': label } : { 'aria-hidden': true })}
    />
  );
}
