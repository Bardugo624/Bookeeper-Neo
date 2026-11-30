import { Icon } from '@bookeeper/ui/base';
import { Link, Navigate, NavLink, Outlet, useParams } from 'react-router';
import { useServers, type ServerSummary } from '../bridge';
import { StatusDot } from '../kit';
import { useLocale, useT } from '../shell/i18n';
import { WindowControls } from '../shell/WindowControls';
import { ServerGlyph, type GlyphName } from './areas/overview/glyphs';
import { AREAS, marks, type Area } from './marks';
import styles from './ServerLayout.module.css';

/** The server of the route `/server/:id/…`; undefined while the list loads, or when there is no such server. */
export function useServer(): ServerSummary | undefined {
  const { id = '' } = useParams();
  return useServers().servers.find((s) => s.id === id);
}

const ICONS: Record<Area, GlyphName | 'users'> = {
  overview: 'dashboard',
  updates: 'refresh',
  people: 'users',
  keys: 'key',
  domain: 'globe',
  access: 'terminal',
  logs: 'fileText',
};

/** Where a server is: «Questo computer», or its domain, or the address of its VPS. */
function whereText(server: ServerSummary, thisComputer: string): string {
  if (server.place === 'local') return thisComputer;
  const fromUrl = server.publicUrl?.replace(/^https?:\/\//, '').replace(/[/#?].*$/, '');
  return fromUrl || server.vps?.host || '';
}

function checkedTime(locale: string, iso: string): string | null {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return null;
  return new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hour12: false }).format(ms);
}

/** Inside a server: the sidebar (name, the seven areas, settings) and the area on its right. */
export function ServerLayout() {
  const t = useT();
  const locale = useLocale();
  const { status } = useServers();
  const server = useServer();

  if (!server) {
    // The list is loading: keep the frame. A server that is not there (forgotten, uninstalled) leads back to the list.
    return status === 'ready' || status === 'error' ? <Navigate to="/" replace /> : <div className={styles.layout} aria-busy="true" />;
  }

  const base = `/server/${encodeURIComponent(server.id)}`;
  const m = marks(server.status);
  const time = server.status ? checkedTime(locale, server.status.checkedAt) : null;
  const item = (area: Area | 'settings', icon: GlyphName | 'users' | 'settings') => (
    <NavLink key={area} to={`${base}/${area}`} className={({ isActive }) => (isActive ? `${styles.item} ${styles.active}` : styles.item)}>
      {icon === 'users' || icon === 'settings' ? <Icon name={icon} size={16} /> : <ServerGlyph name={icon} />}
      <span className={styles.label}>{t(`aserver.nav.${area}`)}</span>
      {area === 'overview' && m.problems > 0 ? (
        <span className={styles.badge}>
          <span aria-hidden="true">{m.problems}</span>
          <span className={styles.sr}>{t(`aserver.nav.${'problems'}`, { count: m.problems })}</span>
        </span>
      ) : null}
      {area !== 'overview' && area !== 'settings' && m.dots[area] ? (
        <span className={styles.dot} data-kind={m.dots[area]}>
          <span className={styles.sr}>{t(m.dots[area] === 'warn' ? 'aserver.nav.problemDot' : 'aserver.nav.updateDot')}</span>
        </span>
      ) : null}
    </NavLink>
  );

  return (
    <div className={styles.layout}>
      <aside className={styles.sidebar} data-tauri-drag-region>
        <Link to="/" className={styles.back}>
          <ServerGlyph name="arrowLeft" />
          {t('aserver.nav.back')}
        </Link>
        <div className={styles.who}>
          <div className={styles.nameRow}>
            <StatusDot tone={server.status?.tone ?? 'unknown'} />
            <p className={styles.name}>{server.name}</p>
          </div>
          <p className={styles.where}>{whereText(server, t('aserver.nav.thisComputer'))}</p>
        </div>
        <nav className={styles.nav} aria-label={t('aserver.nav.label')}>
          {AREAS.map((area) => item(area, ICONS[area]))}
        </nav>
        <div className={styles.foot}>
          {item('settings', 'settings')}
          <p className={styles.checked}>{time ? t('aserver.nav.checked', { time }) : t('aserver.nav.notChecked')}</p>
        </div>
      </aside>
      <div className={styles.column}>
        <div className={styles.bar} data-tauri-drag-region>
          <WindowControls />
        </div>
        <div className={styles.main}>
          <Outlet />
        </div>
      </div>
    </div>
  );
}
