import type { ReactNode } from 'react';
import { Link, useNavigate } from 'react-router';
import { Button, Icon, type IconName } from '@bookeeper/ui/base';
import { useT } from '../shell/i18n';
import { CloudGlyph } from './glyphs';
import styles from './FirstRun.module.css';

function Way({ icon, title, text, action, onChoose }: { icon: ReactNode; title: string; text: string; action: string; onChoose: () => void }) {
  return (
    <section className={styles.way}>
      <span className={styles.icon}>{icon}</span>
      <h2 className={styles.wayTitle}>{title}</h2>
      <p className={styles.wayText}>{text}</p>
      <div className={styles.wayAction}>
        <Button variant="secondary" onClick={onChoose}>
          {action}
        </Button>
      </div>
    </section>
  );
}

const MONITOR: IconName = 'monitor';

/** No server yet: two ways to the first one, and a link for the one that already exists. */
export function FirstRun() {
  const t = useT();
  const navigate = useNavigate();
  return (
    <div className={styles.page}>
      <h1 className={styles.title}>{t('alist.first.title')}</h1>
      <p className={styles.intro}>{t('alist.first.intro')}</p>
      <div className={styles.ways}>
        <Way
          icon={<Icon name={MONITOR} size={20} />}
          title={t('alist.first.localTitle')}
          text={t('alist.first.localText')}
          action={t('alist.first.localAction')}
          onChoose={() => void navigate('/add?place=local')}
        />
        <Way
          icon={<CloudGlyph size={20} />}
          title={t('alist.first.vpsTitle')}
          text={t('alist.first.vpsText')}
          action={t('alist.first.vpsAction')}
          onChoose={() => void navigate('/add?place=vps')}
        />
      </div>
      <p className={styles.connect}>
        {t('alist.first.haveOne')} <Link to="/connect">{t('alist.first.connect')}</Link>
      </p>
    </div>
  );
}
