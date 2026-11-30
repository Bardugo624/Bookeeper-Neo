import { Link } from 'react-router';
import { Icon } from '@bookeeper/ui/base';
import { useT } from '../shell/i18n';
import styles from './AddCard.module.css';

/** The dashed box at the end of the grid: it leads to the wizard. */
export function AddCard() {
  const t = useT();
  return (
    <Link to="/add" className={styles.add}>
      <Icon name="plus" size={22} />
      <span className={styles.title}>{t('alist.add.title')}</span>
      <small className={styles.hint}>{t('alist.add.hint')}</small>
    </Link>
  );
}
