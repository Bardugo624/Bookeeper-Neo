import { t as translate } from '@bookeeper/i18n';
import { describe, expect, it } from 'vitest';
import { formatChecked } from './format';

const tr = (locale: 'it' | 'en') => (key: string, vars?: Record<string, string | number>) => translate(locale, key, vars);

describe('formatChecked', () => {
  const now = Date.parse('2026-11-30T10:00:00Z');
  it('says «ora» for zero minutes', () => {
    expect(formatChecked(tr('it'), 'it', '2026-11-30T09:59:40Z', now)).toBe('Controllato ora');
    expect(formatChecked(tr('en'), 'en', '2026-11-30T09:59:40Z', now)).toBe('Checked just now');
  });
  it('counts the minutes after that', () => {
    expect(formatChecked(tr('it'), 'it', '2026-11-30T09:58:00Z', now)).toBe('Controllato 2 minuti fa');
  });
});
