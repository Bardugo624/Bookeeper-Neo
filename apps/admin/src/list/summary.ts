import type { ServerId, ServerSummary } from '../bridge/types';
import type { Translate } from '../shell/i18n';

/** «uno», «due»… up to ten, as the sketches say them; digits after that. */
function spoken(t: Translate, n: number): string {
  return n >= 1 && n <= 10 ? t(`alist.numbers.${n}`) : String(n);
}

/**
 * The line under the title: «2 server · uno ha un aggiornamento», «5 server · due chiedono attenzione · uno si sta
 * aggiornando», «1 server · va tutto bene». `working` holds the servers a live operation runs on; a status with the
 * `work` tone counts too.
 */
export function summaryLine(servers: ServerSummary[], working: ReadonlySet<ServerId>, t: Translate): string {
  const busy = (s: ServerSummary) => working.has(s.id) || s.status?.tone === 'work';
  const attention = servers.filter((s) => !busy(s) && s.status?.tone === 'warn').length;
  const updating = servers.filter(busy).length;
  const updates = servers.filter((s) => !busy(s) && s.status?.update != null).length;

  const parts = [t(`alist.summary.${'servers'}`, { count: servers.length })];
  for (const [key, n] of [
    ['attention', attention],
    ['working', updating],
    ['update', updates],
  ] as const) {
    if (n > 0) parts.push(t(`alist.summary.${key}`, { count: n, n: spoken(t, n) }));
  }
  if (parts.length === 1) parts.push(t('alist.summary.allGood'));
  return parts.join(' · ');
}
