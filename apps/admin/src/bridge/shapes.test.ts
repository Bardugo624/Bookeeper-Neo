import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import shapes from './shapes.fixture.json';

const fixture = shapes as Record<string, Record<string, unknown>[]>;

const TYPES = [
  'AppInfo', 'AppUpdate', 'ServerSummary', 'StatusSnapshot', 'StatusEvent', 'ProgressEvent', 'TechLine', 'CmdError',
  'OpOutcome', 'VpsAuth', 'ConnectResult', 'Checks', 'DomainCheck', 'OwnerInvite', 'OwnerForm', 'AdoptFound',
  'LibraryRef', 'Person', 'Invite', 'CreatedInvite', 'ReleaseInfo', 'HistoryEntry', 'GoogleKeyInfo', 'GoogleKeySave',
  'SourceStat', 'TlsInfo', 'AccessInfo', 'LogLine',
];

describe('shapes fixture', () => {
  it.each(TYPES)('has examples of %s', (type) => {
    expect(Array.isArray(fixture[type])).toBe(true);
    expect(fixture[type]!.length).toBeGreaterThan(0);
  });

  it('writes absent values as null, never leaves them out', () => {
    const nulls = JSON.stringify(fixture);
    expect(nulls).toContain('null');
    expect(nulls).not.toContain('undefined');
    // Every example of a type has the same keys as the first, apart from the variants of a union.
    for (const type of ['AppInfo', 'ServerSummary', 'StatusSnapshot', 'Person', 'ProgressEvent']) {
      const [first, ...rest] = fixture[type]!;
      for (const other of rest) expect(Object.keys(other).sort()).toEqual(Object.keys(first!).sort());
    }
  });

  const variants: [string, string, string[]][] = [
    ['OpOutcome', 'ok', ['true', 'false']],
    ['VpsAuth', 'kind', ['password', 'thisKey', 'keyFile']],
    ['ConnectResult', 'state', ['ok', 'hostKey']],
    ['AddressChoice', 'kind', ['caddy', 'external', 'home']],
  ];
  it.each(variants)('has every variant of %s', (type, tag, expected) => {
    const found = new Set(fixture[type]!.map((e) => String(e[tag])));
    expect([...found].sort()).toEqual([...expected].sort());
  });
});

describe('shapes fixture covers the string unions', () => {
  const src = readFileSync(resolve(__dirname, 'types.ts'), 'utf8');
  const literals = (name: string) => {
    const m = new RegExp(`export type ${name} =\\s*((?:\\|?\\s*'[A-Za-z_0-9]+'\\s*)+);`).exec(src);
    return [...m![1]!.matchAll(/'([^']+)'/g)].map((x) => x[1]!);
  };
  const values = (type: string, field: string, nested?: (e: Record<string, unknown>) => unknown[]) =>
    new Set(fixture[type]!.flatMap((e) => (nested ? nested(e) : [e[field]])).map(String));
  const cases: [string, Set<string>][] = [
    ['OpKind', new Set([...values('ProgressEvent', 'op'), ...values('TechLine', 'op')])],
    ['StepId', values('ProgressEvent', 'step')],
    ['ErrorCode', new Set([...values('CmdError', 'code'), ...values('OpOutcome', 'error')])],
    ['JournalKind', values('ServerSummary', '', (e) => (e.journal as { kind: string }[]).map((j) => j.kind))],
    ['GoogleState', new Set([...values('GoogleKeyInfo', 'status'), ...values('StatusSnapshot', '', (e) => [(e.facts as { google: string }).google])])],
    ['Tone', new Set([...values('StatusSnapshot', 'tone'), ...values('ServerSummary', '', (e) => [(e.status as { tone: string } | null)?.tone])])],
    ['Place', new Set([...values('ServerSummary', 'place'), ...values('Checks', 'place')])],
    ['Channel', new Set([...values('ServerSummary', 'channel'), ...values('ReleaseInfo', 'channel')])],
    ['Role', new Set([...values('Person', 'role'), ...values('Invite', 'role')])],
    ['HeadlineKey', values('StatusSnapshot', '', (e) => [(e.headline as { key: string }).key])],
    ['ProblemId', values('StatusSnapshot', '', (e) => (e.problems as { id: string }[]).map((p) => p.id))],
    ['ActionId', values('StatusSnapshot', '', (e) => (e.problems as { action: string }[]).map((p) => p.action))],
    ['CheckId', values('Checks', '', (e) => (e.items as { id: string }[]).map((i) => i.id))],
    ['CheckFix', values('Checks', '', (e) => (e.items as { fix: string }[]).map((i) => i.fix))],
    ['KeyStatus', values('GoogleKeySave', 'status')],
  ];
  it.each(cases)('has every value of %s', (name, found) => {
    for (const v of literals(name)) expect(found.has(v), `${name} ${v}`).toBe(true);
  });
  it('has every result of HistoryEntry', () => {
    expect([...values('HistoryEntry', 'result')].sort()).toEqual(['external', 'failed', 'ok', 'rolledBack']);
  });
  it('has every Role and the arm64 arch', () => {
    const roles = new Set([...values('Person', 'role'), ...values('Invite', 'role')]);
    for (const r of ['owner', 'admin', 'member', 'guest']) expect(roles.has(r)).toBe(true);
    expect(values('Checks', 'arch').has('arm64')).toBe(true);
  });
});
