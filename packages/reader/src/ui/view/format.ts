type T = (key: string, vars?: Record<string, string | number>) => string;

/** «9 min», «11 h 20 min», «meno di 1 min». */
export function formatMinutes(t: T, minutes: number): string {
  if (!(minutes >= 0.5)) return t('reader.time.under_a_minute');
  const total = Math.round(minutes);
  if (total < 60) return t('reader.time.min', { minutes: total });
  const hours = Math.floor(total / 60);
  const rest = total % 60;
  return rest === 0 ? t('reader.time.hours', { hours }) : t('reader.time.hours_min', { hours, minutes: rest });
}

/**
 * «42%», and «0,4%» below 10% so the first chapters do not all read «0%». Takes a 0..1 fraction.
 * 100% only when the caller says this is the last page (`atEnd`); before that it never rounds up to 100.
 */
export function formatPercent(fraction: number, locale = 'it', atEnd = false): string {
  if (atEnd) return '100%';
  const p = Math.min(1, Math.max(0, Number.isFinite(fraction) ? fraction : 0)) * 100;
  const tenth = Math.round(p * 10) / 10;
  if (tenth >= 10) return `${Math.min(99, Math.round(p))}%`;
  const digits = tenth.toFixed(1);
  return `${locale === 'it' ? digits.replace('.', ',') : digits}%`;
}

/** Whole percent; 100 only on the last page (`atEnd`), never from rounding. */
export function percentOf(fraction: number, atEnd = false): number {
  if (atEnd) return 100;
  const f = Math.min(1, Math.max(0, Number.isFinite(fraction) ? fraction : 0));
  return Math.min(99, Math.round(f * 100));
}

/** The percent as written, with its «%»: «8%», «0,4%». Takes a 0..100 percent; 100 is the end, said outright. */
export function percentText(percent: number, locale = 'it'): string {
  return formatPercent(percent / 100, locale, percent >= 100).replace(/[.,]0%$/, '%');
}

/**
 * «Torna al 45%», «Torna all'8%», «Torna allo 0,4%»: the Italian article follows the number as written
 * («0», «0,x» → allo; 1, 8, 11, 80–89 → all'; else al). Keys are `<base>_al`, `<base>_all`, `<base>_allo`;
 * English has the same three with the same text. Takes a 0..100 percent.
 */
export function percentPhrase(t: T, base: string, percent: number, locale = 'it'): string {
  const text = percentText(percent, locale);
  const whole = Number.parseInt(text, 10);
  const form = whole === 0 ? 'allo' : whole === 1 || whole === 8 || whole === 11 || (whole >= 80 && whole <= 89) ? 'all' : 'al';
  return t(`${base}_${form}`, { percent: text });
}
