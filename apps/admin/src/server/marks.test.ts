import { describe, expect, it } from 'vitest';
import type { Problem, ProblemId, StatusSnapshot } from '../bridge/types';
import { marks } from './marks';

function status(ids: ProblemId[], update: StatusSnapshot['update'] = null): StatusSnapshot {
  const problems: Problem[] = ids.map((id) => ({ id, params: {}, action: null }));
  return {
    checkedAt: '2026-11-30T21:14:00Z',
    tone: ids.length ? 'warn' : 'ok',
    headline: { key: ids.length ? 'certExpiring' : 'allGood', params: {} },
    problems,
    facts: {
      version: '2.5.0',
      address: null,
      httpsUntil: null,
      diskFreeBytes: null,
      diskTotalBytes: null,
      google: 'active',
      runningSince: null,
      people: null,
      pendingInvites: null,
      ssh: null,
      lastAnswer: null,
    },
    update,
  };
}

describe('marks', () => {
  it('marks nothing without a status', () => {
    expect(marks(null)).toEqual({ problems: 0, dots: {} });
  });

  it.each([
    ['certExpiring', 'domain'],
    ['googleInvalid', 'keys'],
    ['googleQuota', 'keys'],
    ['keyRefused', 'access'],
    ['hostKeyChanged', 'access'],
    ['updateRolledBack', 'updates'],
    ['rollbackFailed', 'updates'],
    ['serverStopped', 'logs'],
  ] as const)('puts the amber dot of %s on %s', (id, area) => {
    expect(marks(status([id])).dots).toEqual({ [area]: 'warn' });
  });

  it('counts every problem on the overview, even the ones with no item of their own', () => {
    const m = marks(status(['certExpiring', 'googleQuota', 'diskLow', 'vpsDown']));
    expect(m.problems).toBe(4);
    expect(m.dots).toEqual({ domain: 'warn', keys: 'warn' });
  });

  it('gives «Aggiornamenti» the accent dot for a new version with no problem of its own', () => {
    expect(marks(status([], { version: '2.5.1' })).dots).toEqual({ updates: 'accent' });
    expect(marks(status(['certExpiring'], { version: '2.5.1' })).dots).toEqual({ domain: 'warn', updates: 'accent' });
  });

  it('keeps the amber dot, not the accent one, when the update itself has trouble', () => {
    expect(marks(status(['updateRolledBack'], { version: '2.5.1' })).dots).toEqual({ updates: 'warn' });
    expect(marks(status(['rollbackFailed'], { version: '2.5.1' })).dots).toEqual({ updates: 'warn' });
  });

  it('has no dot on «Aggiornamenti» when nothing is new', () => {
    expect(marks(status([])).dots.updates).toBeUndefined();
  });
});
