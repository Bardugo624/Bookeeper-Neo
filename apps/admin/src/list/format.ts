import type { Locale } from '@bookeeper/i18n';
import type { Translate } from '../shell/i18n';

const DAY = 24 * 60 * 60 * 1000;

function startOfDay(ms: number): number {
  const d = new Date(ms);
  d.setHours(0, 0, 0, 0);
  return d.getTime();
}

/** «27 febbraio». */
export function formatDate(locale: Locale, iso: string): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return '—';
  return new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(ms);
}

/** «oggi, 19:12», «ieri, 18:40», «27 febbraio, 09:05». */
export function formatDayTime(t: Translate, locale: Locale, iso: string, now: number): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return '—';
  const days = Math.round((startOfDay(ms) - startOfDay(now)) / DAY);
  const day =
    days === 0 || days === -1
      ? new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(days, 'day')
      : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(ms);
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hour12: false }).format(ms);
  return t('alist.card.values.dayTime', { day, time });
}

/** «Controllato 2 minuti fa», «Controllato ora». */
export function formatChecked(t: Translate, locale: Locale, iso: string, now: number): string {
  const ms = Date.parse(iso);
  const minutes = Number.isNaN(ms) ? 0 : Math.max(0, Math.floor((now - ms) / 60_000));
  if (minutes === 0) return t('alist.card.checkedNow');
  return t('alist.card.checked', { when: new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(-minutes, 'minute') });
}
