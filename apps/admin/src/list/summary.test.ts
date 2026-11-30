import { t as translate, type Locale } from '@bookeeper/i18n';
import { describe, expect, it } from 'vitest';
import type { ServerSummary, StatusSnapshot, Tone } from '../bridge/types';
import { summaryLine } from './summary';

const tr = (locale: Locale) => (key: string, vars?: Record<string, string | number>) => translate(locale, key, vars);

function server(id: string, tone: Tone | null, update = false): ServerSummary {
  const status = (
    tone === null
      ? null
      : {
          checkedAt: new Date().toISOString(),
          tone,
          headline: { key: 'allGood', params: {} },
          problems: [],
          facts: {},
          update: update ? { version: '2.5.1' } : null,
        }
  ) as StatusSnapshot | null;
  return { id, name: id, place: 'local', status } as ServerSummary;
}

const none = new Set<string>();

describe('summaryLine', () => {
  it('says the update', () => {
    expect(summaryLine([server('a', 'ok'), server('b', 'ok', true)], none, tr('it'))).toBe('2 server · uno ha un aggiornamento');
  });

  it('says the attention and the work, with the numbers in letters', () => {
    const servers = [server('a', 'ok'), server('b', 'warn'), server('c', 'work', true), server('d', 'warn'), server('e', 'unknown')];
    expect(summaryLine(servers, none, tr('it'))).toBe('5 server · due chiedono attenzione · uno si sta aggiornando');
  });

  it('counts a live operation as work, even before the status says so', () => {
    const servers = [server('a', 'ok', true), server('b', 'ok')];
    expect(summaryLine(servers, new Set(['a']), tr('it'))).toBe('2 server · uno si sta aggiornando');
  });

  it('says all is well, in the singular too', () => {
    expect(summaryLine([server('a', 'ok')], none, tr('it'))).toBe('1 server · va tutto bene');
  });

  it('keeps digits above ten', () => {
    const servers = Array.from({ length: 11 }, (_, i) => server(`s${i}`, 'warn'));
    expect(summaryLine(servers, none, tr('it'))).toBe('11 server · 11 chiedono attenzione');
  });

  it('speaks English', () => {
    expect(summaryLine([server('a', 'ok')], none, tr('en'))).toBe('1 server · all is well');
    const servers = [server('a', 'ok', true), server('b', 'warn'), server('c', 'warn'), server('d', 'work')];
    expect(summaryLine(servers, none, tr('en'))).toBe('4 servers · two need attention · one is updating · one has an update');
  });

  it('stale_statuses_are_not_counted', () => {
    const old = server('a', 'warn', true);
    old.status = { ...old.status!, checkedAt: new Date(Date.now() - 20 * 60_000).toISOString() };
    expect(summaryLine([old, server('b', 'ok')], none, tr('it'))).toBe('2 server · va tutto bene');
  });
});
