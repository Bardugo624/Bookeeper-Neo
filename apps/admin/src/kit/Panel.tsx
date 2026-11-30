import type { ComponentProps } from 'react';
import styles from './Panel.module.css';

export interface PanelProps extends ComponentProps<'div'> {
  /** The element: `article` for a card with its own title. */
  as?: 'div' | 'section' | 'article';
}

/** A card: surface, border, radius 12, the first shadow. */
export function Panel({ as: Tag = 'div', className, ...rest }: PanelProps) {
  return <Tag {...rest} className={className ? `${styles.panel} ${className}` : styles.panel} />;
}
