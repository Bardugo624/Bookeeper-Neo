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
