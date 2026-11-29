import type { ProviderStats } from '@bookeeper/api';

export type SourceState = { kind: 'active' } | { kind: 'paused'; until: number } | { kind: 'notSet' };

/** A source without a key is "to configure"; a paused one says until when; otherwise it is active. */
export function sourceState(p: ProviderStats, nowSeconds: number): SourceState {
  if (!p.configured) return { kind: 'notSet' };
  if (p.paused_until != null && p.paused_until > nowSeconds) return { kind: 'paused', until: p.paused_until };
  return { kind: 'active' };
}

/** «0,8 s», in the language of the app. */
export function formatSeconds(locale: string, ms: number): string {
  const s = new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 1 }).format(ms / 1000);
  return `${s} s`;
}
