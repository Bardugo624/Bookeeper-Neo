import { t } from '@bookeeper/i18n';
import { describe, expect, it } from 'vitest';
import type { Problem, StatusSnapshot } from '../bridge/types';
import { formatDuration, formatSize, headlineText, problemText } from './text';

const tr = (locale: 'it' | 'en') => (key: string, vars?: Record<string, string | number>) => t(locale, key, vars);
const now = Date.parse('2026-11-30T12:00:00Z');
const h = (key: StatusSnapshot['headline']['key'], params: Record<string, string | number> = {}) => ({ key, params });

describe('headlineText', () => {
  it('says the sentences of the spec', () => {
    const it_ = tr('it');
    expect(headlineText(it_, 'it', h('serverStopped', { since: '2026-11-27T12:00:00Z' }), now)).toBe('Non risponde da 3 giorni');
    expect(headlineText(it_, 'it', h('vpsDown', { since: '2026-11-30T09:00:00Z' }), now)).toBe('La VPS non risponde da 3 ore');
    expect(headlineText(it_, 'it', h('updateRolledBack', { from: '2.5.0', to: '2.5.1' }), now)).toBe('Aggiornamento annullato: è tornato alla 2.5.0');
    expect(headlineText(it_, 'it', h('diskLow', { free: 1_400_000_000 }), now)).toBe('Restano 1,4 GB sul disco');
    expect(headlineText(it_, 'it', h('updateAvailable', { version: '2.5.1' }), now)).toBe('C’è la versione 2.5.1');
    expect(headlineText(it_, 'it', h('allGood'), now)).toBe('Va tutto bene');
  });

  it('uses the singular of the certificate', () => {
    const it_ = tr('it');
    expect(headlineText(it_, 'it', h('certExpiring', { days: 6 }), now)).toBe('Il certificato scade fra 6 giorni');
    expect(headlineText(it_, 'it', h('certExpiring', { days: 1 }), now)).toBe('Il certificato scade fra 1 giorno');
    expect(headlineText(tr('en'), 'en', h('certExpiring', { days: 1 }), now)).toBe('The certificate expires in 1 day');
  });

  it('names the work in progress', () => {
    const it_ = tr('it');
    expect(headlineText(it_, 'it', h('working', { op: 'update', version: '2.5.1' }), now)).toBe('Aggiorno alla 2.5.1');
    expect(headlineText(it_, 'it', h('working', { op: 'install' }), now)).toBe('Installo Bookeeper');
    expect(headlineText(it_, 'it', h('working', { op: 'rollback', version: '2.5.0' }), now)).toBe('Torno alla 2.5.0');
  });
});

describe('problemText', () => {
  it('gives a title and a text', () => {
    const problem: Problem = { id: 'updateRolledBack', params: { from: '2.5.0', to: '2.5.1' }, action: 'retryUpdate' };
    const { title, text } = problemText(tr('it'), 'it', problem, now);
    expect(title).toBe('Aggiornamento annullato');
    expect(text).toContain('2.5.1');
    expect(text).toContain('2.5.0');
  });

  it('an_unknown_cert_reason_uses_the_generic_text', () => {
    const generic = t('it', 'admin.problems.certExpiring.text');
    const of = (reason: string) => problemText(tr('it'), 'it', { id: 'certExpiring', params: { days: 5, reason }, action: 'seeWhy' } as Problem, now).text;
    expect(of('ratelimit')).toBe(generic);
    expect(of('dns')).toBe(t('it', 'admin.problems.certExpiring.reason.dns'));
  });
});

describe('formatters', () => {
  it('picks the biggest whole unit', () => {
    expect(formatDuration('en', 5 * 60_000)).toBe('5 minutes');
    expect(formatDuration('en', 90 * 60_000)).toBe('1 hour');
    expect(formatDuration('en', 0)).toBe('1 minute');
    expect(formatSize('en', 1_400_000_000)).toBe('1.4 GB');
    expect(formatSize('en', 31_000_000)).toBe('31 MB');
  });
});
