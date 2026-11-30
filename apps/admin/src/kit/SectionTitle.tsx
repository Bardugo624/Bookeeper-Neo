import type { ReactNode } from 'react';
import styles from './SectionTitle.module.css';

/** The title of a group: small, spaced capitals, like the groups of the Etichette. */
export function SectionTitle({ children }: { children: ReactNode }) {
  return <h2 className={styles.title}>{children}</h2>;
}
