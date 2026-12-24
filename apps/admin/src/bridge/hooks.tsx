import { createContext, useContext, useEffect, useMemo, useState, type ReactNode } from 'react';
import { createStore, useStore, type StoreApi } from 'zustand';
import { asAdminError, type AdminError } from './errors';
import type { AppInfo, Bridge, OpKind, ProgressEvent, ServerId, ServerSummary, StatusSnapshot, TechLine } from './types';

/** How often every server is checked again while the page is open. */
export const RECHECK_MS = 5 * 60 * 1000;

export interface ServersState {
  status: 'loading' | 'ready' | 'error';
  servers: ServerSummary[];
  error: AdminError | null;
  /** Reads the list again, and checks every server. */
  reload(): Promise<void>;
  /** Checks one server; its new status lands in the list. */
  check(id: ServerId): Promise<StatusSnapshot | null>;
}

type ServersStore = StoreApi<ServersState> & { start(): () => void };

function createServersStore(bridge: Bridge): ServersStore {
  const store = createStore<ServersState>()((set, get) => {
    const setStatus = (id: ServerId, status: StatusSnapshot) =>
      set((s) => ({ servers: s.servers.map((x) => (x.id === id ? { ...x, status } : x)) }));

    const check = async (id: ServerId) => {
      try {
        const status = await bridge.serverCheck(id);
        setStatus(id, status);
        return status;
      } catch {
        // A failed check leaves the last known status in place.
        return null;
      }
    };

    return {
      status: 'loading',
      servers: [],
      error: null,
      check,
      async reload() {
        try {
          const servers = await bridge.serversList();
          set({ status: 'ready', servers, error: null });
          await Promise.all(servers.map((s) => get().check(s.id)));
        } catch (e) {
          set({ status: 'error', error: asAdminError(e) });
        }
      },
    };
  });

  return Object.assign(store, {
    start() {
      let alive = true;
      let off: (() => void) | undefined;
      void store.getState().reload();
      bridge
        .onStatus((e) => {
          store.setState((s) => ({ servers: s.servers.map((x) => (x.id === e.serverId ? { ...x, status: e.status } : x)) }));
        })
        .then(
          (fn) => {
            if (alive) off = fn;
            else fn();
          },
          () => undefined,
        );
      const timer = setInterval(() => {
        const { servers, check } = store.getState();
        servers.forEach((s) => void check(s.id));
      }, RECHECK_MS);
      return () => {
        alive = false;
        off?.();
        clearInterval(timer);
      };
    },
  });
}

interface BridgeContextValue {
  bridge: Bridge;
  servers: ServersStore;
}

const BridgeContext = createContext<BridgeContextValue | null>(null);

/** Gives the page its bridge, and keeps the list of servers fresh while it is mounted. */
export function BridgeProvider({ bridge, children }: { bridge: Bridge; children: ReactNode }) {
  const value = useMemo<BridgeContextValue>(() => ({ bridge, servers: createServersStore(bridge) }), [bridge]);
  useEffect(() => value.servers.start(), [value]);
  return <BridgeContext.Provider value={value}>{children}</BridgeContext.Provider>;
}

function useContextValue(): BridgeContextValue {
  const value = useContext(BridgeContext);
  if (!value) throw new Error('BridgeProvider is missing');
  return value;
}

export function useBridge(): Bridge {
  return useContextValue().bridge;
}

/** The servers and their statuses: loaded at start, kept fresh by `admin://status` and a check every 5 minutes. */
export function useServers(): ServersState {
  return useStore(useContextValue().servers);
}

export interface LiveOp {
  /** The operation the events belong to; null before the first one. */
  op: OpKind | null;
  /** The last event of each step, in the order the steps first appeared. */
  steps: ProgressEvent[];
  /** The «Dettagli tecnici» lines of the operation. */
  lines: TechLine[];
  /** Forgets the events, when the screen shows the result and moves on. */
  reset(): void;
}

interface OpState {
  op: OpKind | null;
  steps: ProgressEvent[];
  lines: TechLine[];
  /** How many lines had arrived when the last run finished: later ones belong to the next run. */
  mark: number;
  /** The operation this run replaced: its late lines are not this run's. */
  prev: OpKind | null;
  /** Lines of `prev` that came after this run finished: late ones, or the first of a new run. Its next event tells. */
  held: TechLine[];
}

const EMPTY_OP: OpState = { op: null, steps: [], lines: [], mark: 0, prev: null, held: [] };

/** The events of the operation running on server `id`: other servers' events are ignored. */
export function useLiveOp(id: ServerId): LiveOp {
  const bridge = useBridge();
  const [state, setState] = useState<OpState>(EMPTY_OP);

  useEffect(() => {
    let alive = true;
    const offs: Array<() => void> = [];
    const keep = (p: Promise<() => void>) =>
      p.then(
        (fn) => (alive ? offs.push(fn) : fn()),
        () => undefined,
      );
    keep(
      bridge.onProgress((e) => {
        if (e.serverId !== id) return;
        setState((s) => {
          // A new run starts when the operation changes, or when a step already seen comes back
          // after the previous run has finished (a retry): the old run's events go. The technical
          // lines that arrived after it finished are the new run's first ones, and stay.
          const finished = s.steps.length > 0 && s.steps.every((x) => x.state !== 'running');
          const again = finished && s.steps.some((x) => x.step === e.step);
          const fresh = (s.op !== null && s.op !== e.op) || again;
          const base: OpState = fresh ? { ...EMPTY_OP, op: e.op, prev: s.op !== null && s.op !== e.op ? s.op : s.prev, lines: finished ? [...s.lines.slice(s.mark), ...s.held].filter((l) => l.op === e.op) : [] } : s;
          const steps = base.steps.some((x) => x.step === e.step)
            ? base.steps.map((x) => (x.step === e.step ? e : x))
            : [...base.steps, e];
          const done = steps.every((x) => x.state !== 'running');
          return { op: e.op, steps, lines: base.lines, mark: done ? base.lines.length : base.mark, prev: base.prev, held: base.held };
        });
      }),
    );
    keep(
      bridge.onTech((l) => {
        if (l.serverId !== id) return;
        setState((s) => {
          // A late line of the operation this run replaced goes nowhere; a line of any other
          // operation starts a new run.
          // Once the current run has finished, that operation may be starting again: its lines wait
          // for the event that says so, and the finished run stays on screen.
          const finished = s.steps.length > 0 && s.steps.every((x) => x.state !== 'running');
          if (l.op !== s.op && l.op === s.prev) return finished ? { ...s, held: [...s.held, l] } : s;
          const base = s.op !== null && s.op !== l.op ? EMPTY_OP : s;
          return { op: l.op, steps: base.steps, lines: [...base.lines, l], mark: base.mark, prev: s.op !== null && s.op !== l.op ? s.op : base.prev, held: base.held };
        });
      }),
    );
    return () => {
      alive = false;
      offs.forEach((fn) => fn());
    };
  }, [bridge, id]);

  return useMemo(() => ({ op: state.op, steps: state.steps, lines: state.lines, reset: () => setState(EMPTY_OP) }), [state]);
}

/** The computer and app facts; null until they arrive. */
export function useAppInfo(): AppInfo | null {
  const bridge = useBridge();
  const [info, setInfo] = useState<AppInfo | null>(null);
  useEffect(() => {
    let alive = true;
    bridge.appInfo().then(
      (v) => alive && setInfo(v),
      () => undefined,
    );
    return () => {
      alive = false;
    };
  }, [bridge]);
  return info;
}
