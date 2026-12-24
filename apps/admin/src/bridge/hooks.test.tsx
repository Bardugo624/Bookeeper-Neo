import { act, renderHook, waitFor } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { BridgeProvider, RECHECK_MS, useAppInfo, useBridge, useLiveOp, useServers } from './hooks';
import { createMockBridge, emptyMockData, type MockBridge, type MockData } from './mock';
import shapes from './shapes.fixture.json';
import type { ProgressEvent, ServerSummary, StatusSnapshot, TechLine } from './types';

const fixture = shapes as unknown as { ServerSummary: ServerSummary[]; StatusSnapshot: StatusSnapshot[] };
const [first, second] = fixture.ServerSummary as [ServerSummary, ServerSummary];

function setup(patch: Partial<MockData> = {}) {
  const bridge = createMockBridge({ ...emptyMockData(), servers: [first, second], checks: { s1: fixture.StatusSnapshot[0]! }, ...patch });
  const wrapper = ({ children }: { children: ReactNode }) => <BridgeProvider bridge={bridge}>{children}</BridgeProvider>;
  return { bridge, wrapper };
}

/** Grabs the handler a hook registered with `onStatus`/`onProgress`/`onTech`, to play events by hand. */
function spy(bridge: MockBridge) {
  const handlers: { progress: Array<(e: ProgressEvent) => void>; tech: Array<(l: TechLine) => void>; status: Array<(e: never) => void> } = {
    progress: [],
    tech: [],
    status: [],
  };
  const onProgress = bridge.onProgress;
  const onTech = bridge.onTech;
  const onStatus = bridge.onStatus;
  bridge.onProgress = (h) => (handlers.progress.push(h), onProgress(h));
  bridge.onTech = (h) => (handlers.tech.push(h), onTech(h));
  bridge.onStatus = (h) => (handlers.status.push(h as never), onStatus(h));
  return handlers;
}

describe('useServers', () => {
  it('loads the servers and checks each one at start', async () => {
    const { bridge, wrapper } = setup();
    const { result } = renderHook(() => useServers(), { wrapper });
    expect(result.current.status).toBe('loading');
    await waitFor(() => expect(result.current.status).toBe('ready'));
    expect(result.current.servers.map((s) => s.id)).toEqual(['s1', 's2']);
    await waitFor(() => expect(bridge.calls.filter((c) => c.method === 'serverCheck').map((c) => c.args[0]).sort()).toEqual(['s1', 's2']));
  });

  it('puts the answer of a check in the list', async () => {
    const warn = fixture.StatusSnapshot[4]!;
    const { wrapper } = setup({ checks: { s1: warn } });
    const { result } = renderHook(() => useServers(), { wrapper });
    await waitFor(() => expect(result.current.servers[0]?.status).toEqual(warn));
  });

  it('updates on admin://status', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useServers(), { wrapper });
    await waitFor(() => expect(result.current.status).toBe('ready'));
    await waitFor(() => expect(handlers.status).toHaveLength(1));
    const next = fixture.StatusSnapshot[2]!;
    act(() => handlers.status[0]!({ serverId: 's2', status: next } as never));
    expect(result.current.servers.find((s) => s.id === 's2')?.status).toEqual(next);
    expect(result.current.servers.find((s) => s.id === 's1')?.status).toEqual(fixture.StatusSnapshot[0]);
  });

  it('reports a list that cannot be read', async () => {
    const { wrapper } = setup({ errors: { serversList: 'io' } });
    const { result } = renderHook(() => useServers(), { wrapper });
    await waitFor(() => expect(result.current.status).toBe('error'));
    expect(result.current.error?.code).toBe('io');
  });

  it('checks again every 5 minutes', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { bridge, wrapper } = setup();
      const { result } = renderHook(() => useServers(), { wrapper });
      await waitFor(() => expect(result.current.status).toBe('ready'));
      await waitFor(() => expect(bridge.calls.filter((c) => c.method === 'serverCheck')).toHaveLength(2));
      await act(async () => {
        await vi.advanceTimersByTimeAsync(RECHECK_MS + 10);
      });
      expect(bridge.calls.filter((c) => c.method === 'serverCheck').length).toBeGreaterThanOrEqual(4);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe('useLiveOp', () => {
  const progress = (serverId: string, step: ProgressEvent['step'], state: ProgressEvent['state'], op: ProgressEvent['op'] = 'install'): ProgressEvent => ({
    serverId,
    op,
    step,
    state,
    fraction: null,
    bytes: null,
  });
  const line = (serverId: string, text: string): TechLine => ({ serverId, op: 'install', kind: 'out', text });

  it('follows the events of its server and ignores the others', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.progress).toHaveLength(1));
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'prepare', 'running'));
      handlers.progress[0]!(progress('s2', 'download', 'running'));
      handlers.tech[0]!(line('s1', 'uno'));
      handlers.tech[0]!(line('s2', 'altro'));
      handlers.progress[0]!(progress('s1', 'prepare', 'done'));
      handlers.progress[0]!(progress('s1', 'download', 'running'));
    });
    expect(result.current.op).toBe('install');
    expect(result.current.steps.map((s) => `${s.step}:${s.state}`)).toEqual(['prepare:done', 'download:running']);
    expect(result.current.lines.map((l) => l.text)).toEqual(['uno']);
  });

  it('starts afresh when another operation begins, and can be reset', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.progress).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'prepare', 'done'));
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
    });
    expect(result.current.op).toBe('update');
    expect(result.current.steps.map((s) => s.step)).toEqual(['download']);
    act(() => result.current.reset());
    expect(result.current.op).toBeNull();
    expect(result.current.steps).toEqual([]);
  });

  it('starts afresh on a retry of the same kind, and on a line of a new operation', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'download', 'failed', 'update'));
      handlers.tech[0]!({ ...line('s1', 'vecchia'), op: 'update' });
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
    });
    expect(result.current.steps.map((s) => `${s.step}:${s.state}`)).toEqual(['download:running']);
    act(() => handlers.tech[0]!({ ...line('s1', 'nuova'), op: 'restart' }));
    expect(result.current.op).toBe('restart');
    expect(result.current.steps).toEqual([]);
    expect(result.current.lines.map((l) => l.text)).toEqual(['nuova']);
  });

  it('the_first_tech_lines_of_a_new_run_are_kept', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
      handlers.tech[0]!({ ...line('s1', 'vecchia'), op: 'update' });
      handlers.progress[0]!(progress('s1', 'download', 'failed', 'update'));
      // The retry's first lines come before its first progress event.
      handlers.tech[0]!({ ...line('s1', 'nuova 1'), op: 'update' });
      handlers.tech[0]!({ ...line('s1', 'nuova 2'), op: 'update' });
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
      handlers.tech[0]!({ ...line('s1', 'nuova 3'), op: 'update' });
    });
    expect(result.current.steps.map((s) => `${s.step}:${s.state}`)).toEqual(['download:running']);
    expect(result.current.lines.map((l) => l.text)).toEqual(['nuova 1', 'nuova 2', 'nuova 3']);
  });

  it('late_lines_of_a_finished_op_do_not_reach_the_next_one', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
      handlers.progress[0]!(progress('s1', 'download', 'done', 'update'));
      handlers.tech[0]!({ ...line('s1', 'tardiva'), op: 'update' });
      handlers.progress[0]!(progress('s1', 'stop', 'running', 'restart'));
      handlers.tech[0]!({ ...line('s1', 'tardiva 2'), op: 'update' });
      handlers.tech[0]!({ ...line('s1', 'giusta'), op: 'restart' });
    });
    expect(result.current.op).toBe('restart');
    expect(result.current.lines.map((l) => l.text)).toEqual(['giusta']);
  });

  it('the_first_lines_of_an_op_run_again_after_another_are_kept', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
      handlers.progress[0]!(progress('s1', 'download', 'done', 'update'));
      handlers.progress[0]!(progress('s1', 'stop', 'running', 'restart'));
      handlers.progress[0]!(progress('s1', 'stop', 'done', 'restart'));
      handlers.tech[0]!({ ...line('s1', 'update 2 first'), op: 'update' });
      handlers.progress[0]!(progress('s1', 'download', 'running', 'update'));
      handlers.tech[0]!({ ...line('s1', 'update 2 second'), op: 'update' });
    });
    expect(result.current.op).toBe('update');
    expect(result.current.lines.map((l) => l.text)).toEqual(['update 2 first', 'update 2 second']);
  });

  it('a_late_line_does_not_clear_the_run_that_finished_after_it', async () => {
    const { bridge, wrapper } = setup();
    const handlers = spy(bridge);
    const { result } = renderHook(() => useLiveOp('s1'), { wrapper });
    await waitFor(() => expect(handlers.tech).toHaveLength(1));
    act(() => {
      handlers.progress[0]!(progress('s1', 'download', 'done', 'update'));
      handlers.progress[0]!(progress('s1', 'stop', 'running', 'restart'));
      handlers.tech[0]!({ ...line('s1', 'giusta'), op: 'restart' });
      handlers.progress[0]!(progress('s1', 'stop', 'done', 'restart'));
      handlers.tech[0]!({ ...line('s1', 'tardiva'), op: 'update' });
    });
    expect(result.current.op).toBe('restart');
    expect(result.current.steps.map((s) => `${s.step}:${s.state}`)).toEqual(['stop:done']);
    expect(result.current.lines.map((l) => l.text)).toEqual(['giusta']);
  });

  it('stops listening when it unmounts', async () => {
    const off = vi.fn();
    const { bridge, wrapper } = setup();
    bridge.onProgress = async () => off;
    const { unmount } = renderHook(() => useLiveOp('s1'), { wrapper });
    await Promise.resolve();
    unmount();
    expect(off).toHaveBeenCalled();
  });
});

describe('useAppInfo and useBridge', () => {
  it('reads the app info', async () => {
    const { wrapper } = setup();
    const { result } = renderHook(() => useAppInfo(), { wrapper });
    expect(result.current).toBeNull();
    await waitFor(() => expect(result.current?.version).toBe('2.5.0'));
  });

  it('refuses to work without a provider', () => {
    const quiet = vi.spyOn(console, 'error').mockImplementation(() => undefined);
    expect(() => renderHook(() => useBridge())).toThrow();
    quiet.mockRestore();
  });
});
