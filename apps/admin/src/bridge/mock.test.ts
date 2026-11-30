import { describe, expect, it, vi } from 'vitest';
import { AdminError } from './errors';
import { SCENARIOS, createMockBridge, emptyMockData, scenarioFromHash, type MockData } from './mock';
import shapes from './shapes.fixture.json';
import type { Bridge, OpOutcome, ProgressEvent, ServerSummary, TechLine } from './types';

const fixture = shapes as unknown as {
  ServerSummary: ServerSummary[];
  ProgressEvent: ProgressEvent[];
  TechLine: TechLine[];
};
const server = fixture.ServerSummary[0]!;

function data(patch: Partial<MockData> = {}): MockData {
  return { ...emptyMockData(), servers: [server, fixture.ServerSummary[1]!], ...patch };
}

describe('scenarioFromHash', () => {
  it('gives an empty scenario on / for a name that does not exist', () => {
    const s = scenarioFromHash('#scenario=nope');
    expect(s.route).toBe('/');
    expect(s.data).toEqual(emptyMockData());
    expect(scenarioFromHash('').data).toEqual(emptyMockData());
  });

  it('picks the scenario of the hash', () => {
    const scenario = { name: 'probe', route: '/server/x/logs', data: data() };
    SCENARIOS.probe = scenario;
    try {
      expect(scenarioFromHash('#scenario=probe')).toBe(scenario);
    } finally {
      delete SCENARIOS.probe;
    }
  });
});

describe('createMockBridge', () => {
  it('has every method of the bridge', async () => {
    const bridge = createMockBridge(data());
    // The names come from the real bridge: tauri.ts builds the same object.
    const { tauriBridge } = await import('./tauri');
    const methods = Object.keys(tauriBridge()).sort();
    expect(methods.length).toBeGreaterThan(60);
    for (const m of methods) expect(typeof (bridge as unknown as Record<string, unknown>)[m], m).toBe('function');
  });

  it('does not change the data it was given', async () => {
    const source = data();
    const bridge = createMockBridge(source);
    await bridge.serverRename(server.id, 'Altro');
    expect(source.servers[0]!.name).toBe(server.name);
  });

  it('records the calls', async () => {
    const bridge = createMockBridge(data());
    await bridge.serverCheck(server.id);
    await bridge.serverSetChannel(server.id, 'beta');
    expect(bridge.calls).toEqual([
      { method: 'serverCheck', args: [server.id] },
      { method: 'serverSetChannel', args: [server.id, 'beta'] },
    ]);
  });

  it('changes its data: rename, invite, forget', async () => {
    const bridge = createMockBridge(data({ createdInvite: { link: 'l', code: 'c', role: 'member', expiresAt: 'x' } }));
    await bridge.serverRename(server.id, 'Nuovo nome');
    expect((await bridge.serversList())[0]!.name).toBe('Nuovo nome');
    expect(await bridge.invitesList(server.id)).toHaveLength(0);
    await bridge.inviteCreate(server.id, 'guest', 7);
    const invites = await bridge.invitesList(server.id);
    expect(invites).toHaveLength(1);
    expect(invites[0]!.role).toBe('guest');
    await bridge.inviteRevoke(server.id, invites[0]!.id);
    expect(await bridge.invitesList(server.id)).toHaveLength(0);
    await bridge.serverForget(server.id);
    expect((await bridge.serversList()).map((s) => s.id)).not.toContain(server.id);
  });

  it('answers serverCheck with the check of the server, or its saved status', async () => {
    const bridge = createMockBridge(data());
    expect(await bridge.serverCheck(server.id)).toEqual(server.status);
    await expect(bridge.serverCheck('missing')).rejects.toMatchObject({ code: 'not_found' });
  });

  it('emits the events of a script in order, then resolves with the outcome', async () => {
    const outcome: OpOutcome = { ok: false, error: 'health_timeout', step: 'health', rolledBack: true, detail: null };
    const [a, b] = fixture.ProgressEvent as [ProgressEvent, ProgressEvent];
    const line = fixture.TechLine[0]!;
    const bridge = createMockBridge(
      data({
        scripts: {
          updateRun: {
            events: [
              { type: 'progress', event: a },
              { type: 'tech', event: line },
              { type: 'progress', event: b, delayMs: 1 },
            ],
            outcome,
          },
        },
      }),
    );
    const seen: string[] = [];
    await bridge.onProgress((e) => seen.push(`progress:${e.step}`));
    await bridge.onTech((l) => seen.push(`tech:${l.kind}`));
    const result = await bridge.updateRun(server.id, '2.5.1');
    expect(seen).toEqual([`progress:${a.step}`, 'tech:cmd', `progress:${b.step}`]);
    expect(result).toEqual(outcome);
    expect(await bridge.serverRestart(server.id)).toEqual({ ok: true });
  });

  it('plays `live` to a new listener, and stops with the listener', async () => {
    const ev = fixture.ProgressEvent[0]!;
    const bridge = createMockBridge(data({ live: [{ type: 'progress', event: ev }] }));
    const handler = vi.fn();
    const off = await bridge.onProgress(handler);
    await Promise.resolve();
    await Promise.resolve();
    expect(handler).toHaveBeenCalledWith(ev);
    off();
  });

  it('rejects with an AdminError where `errors` says so', async () => {
    const bridge = createMockBridge(
      data({ errors: { peopleList: 'api_forbidden', logsFetch: { code: 'command_failed', detail: 'exit 1' } } }),
    );
    const refused = await bridge.peopleList(server.id).catch((e: unknown) => e);
    expect(refused).toBeInstanceOf(AdminError);
    expect(refused).toMatchObject({ code: 'api_forbidden', detail: null });
    await expect(bridge.logsFetch(server.id)).rejects.toMatchObject({ code: 'command_failed', detail: 'exit 1' });
    expect(bridge.calls.map((c) => c.method)).toEqual(['peopleList', 'logsFetch']);
  });

  it('pins the dark theme when asked', () => {
    expect(createMockBridge(data(), { forcedTheme: 'dark' }).forcedTheme).toBe('dark');
    expect(createMockBridge(data()).forcedTheme).toBeUndefined();
  });
});

// Keeps the compiler honest: the mock is a Bridge.
const _typed: (b: ReturnType<typeof createMockBridge>) => Bridge = (b) => b;
void _typed;
