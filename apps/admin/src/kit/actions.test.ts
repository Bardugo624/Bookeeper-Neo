import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import type { ActionId, ServerSummary } from '../bridge/types';
import shapes from '../bridge/shapes.fixture.json';
import { actionTarget } from './actions';

const base = (shapes as unknown as { ServerSummary: ServerSummary[] }).ServerSummary[0]!;
const server: ServerSummary = { ...base, id: 'abc', status: { ...base.status!, update: { version: '2.5.1' } } };

const ALL: ActionId[] = [
  'resume', 'retryRollback', 'recheck', 'restartServer', 'startDocker', 'reenterPassword', 'openAccess',
  'retryUpdate', 'retryRenewal', 'seeWhy', 'changeGoogleKey', 'update',
];

describe('actionTarget', () => {
  it('knows every ActionId of the contract', () => {
    const declared = /export type ActionId =([^;]*);/.exec(
      // The union in types.ts is the source of truth.
      readFileSync(join(__dirname, '../bridge/types.ts'), 'utf8'),
    )![1]!;
    expect([...declared.matchAll(/'(\w+)'/g)].map((m) => m[1]).sort()).toEqual([...ALL].sort());
  });

  it.each([
    ['resume', '/add/abc'],
    ['update', '/server/abc/updates?confirm=2.5.1'],
    ['retryUpdate', '/server/abc/updates'],
    ['retryRollback', '/server/abc/updates'],
    ['reenterPassword', '/server/abc/access'],
    ['openAccess', '/server/abc/access'],
    ['changeGoogleKey', '/server/abc/keys'],
    ['retryRenewal', '/server/abc/domain'],
    ['seeWhy', '/server/abc/domain'],
  ] as const)('%s goes to %s', (action, to) => {
    expect(actionTarget(action, server)).toEqual({ kind: 'route', to });
  });

  it.each([
    ['restartServer', 'serverRestart'],
    ['startDocker', 'dockerStart'],
    ['recheck', 'serverCheck'],
  ] as const)('%s is a call: %s', (action, call) => {
    expect(actionTarget(action, server)).toEqual({ kind: 'call', call });
  });

  it('leaves the version out when none is known', () => {
    expect(actionTarget('update', { ...server, status: null })).toEqual({ kind: 'route', to: '/server/abc/updates' });
  });

  it('has a destination for every action', () => {
    for (const action of ALL) expect(actionTarget(action, server)).toBeDefined();
  });
});
