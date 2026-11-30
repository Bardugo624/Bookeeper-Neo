import type { Locale } from '@bookeeper/i18n';
import type { Problem, StatusSnapshot } from '../bridge/types';
import type { Translate } from '../shell/i18n';

type Params = Record<string, string | number>;

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

/** «3 giorni», «5 hours»: the biggest whole unit of `ms`, at least one minute. */
export function formatDuration(locale: Locale, ms: number): string {
  const [unit, size] = ms >= DAY ? (['day', DAY] as const) : ms >= HOUR ? (['hour', HOUR] as const) : (['minute', MINUTE] as const);
  const value = Math.max(1, Math.floor(ms / size));
  return new Intl.NumberFormat(locale, { style: 'unit', unit, unitDisplay: 'long' }).format(value);
}

/** «1,4 GB»: decimal units, one digit after the point at most. */
export function formatSize(locale: Locale, bytes: number): string {
  const [unit, size] = bytes >= 1e9 ? (['gigabyte', 1e9] as const) : bytes >= 1e6 ? (['megabyte', 1e6] as const) : (['kilobyte', 1e3] as const);
  return new Intl.NumberFormat(locale, { style: 'unit', unit, maximumFractionDigits: 1 }).format(bytes / size);
}

/** The values the sentences ask for, from the raw ones of the status: `since` → `duration`, `free` → text, `days` → `count`. */
function sentenceParams(locale: Locale, params: Params, now: number): Params {
  const out: Params = { ...params };
  if (typeof params.since === 'string') {
    const since = Date.parse(params.since);
    out.duration = formatDuration(locale, Number.isNaN(since) ? 0 : Math.max(0, now - since));
  }
  if (typeof params.free === 'number') out.free = formatSize(locale, params.free);
  if (typeof params.days === 'number' && !('count' in params)) out.count = params.days;
  return out;
}

/** The sentence of a status: `admin.status.<key>`, or `admin.status.working.<op>` while something runs. */
export function headlineText(t: Translate, locale: Locale, headline: StatusSnapshot['headline'], now = Date.now()): string {
  const params = sentenceParams(locale, headline.params, now);
  if (headline.key === 'working') return t(`admin.status.working.${String(params.op ?? '')}`, params);
  return t(`admin.status.${headline.key}`, params);
}

/** The reasons of the 14B contract; any other one gets the generic text. */
const CERT_REASONS = ['port80', 'dns', 'other', 'renewing', 'external'];

/** The title and the text of a problem. */
export function problemText(t: Translate, locale: Locale, problem: Problem, now = Date.now()): { title: string; text: string } {
  const params = sentenceParams(locale, problem.params, now);
  // The certificate's text follows why it is not renewed (`text` is the one for a status without a reason).
  const reason = problem.id === 'certExpiring' && typeof params.reason === 'string' ? params.reason : '';
  const text = CERT_REASONS.includes(reason) ? `reason.${reason}` : 'text';
  return { title: t(`admin.problems.${problem.id}.title`, params), text: t(`admin.problems.${problem.id}.${text}`, params) };
}
