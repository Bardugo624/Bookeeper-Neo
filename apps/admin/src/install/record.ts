import { useCallback, useEffect, useRef, useState } from 'react';
import { useBridge } from '../bridge';
import { asAdminError } from '../bridge/errors';
import type { Place, ServerId, ServerSummary, Vps } from '../bridge/types';
import type { Translate } from '../shell/i18n';

/** What the page knows of a server that the list does not have yet: carried by the router from the step that made it. */
export interface Seed {
  place: Place;
  name: string;
  vps: Vps | null;
  /** The step to open on; it wins over the saved record. */
  step: string;
}

export interface RecordState {
  loaded: boolean;
  servers: ServerSummary[];
  server: ServerSummary | null;
  /** Reads the record again: every step that ends does it. */
  refresh(): Promise<void>;
}

/** The servers, and the record of `id`, read from the bridge when the view opens and after every step. */
export function useRecord(id: ServerId | undefined): RecordState {
  const bridge = useBridge();
  const [state, setState] = useState<{ loaded: boolean; servers: ServerSummary[] }>({ loaded: false, servers: [] });
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const refresh = useCallback(async () => {
    try {
      const servers = await bridge.serversList();
      if (alive.current) setState({ loaded: true, servers });
    } catch {
      if (alive.current) setState((s) => ({ ...s, loaded: true }));
    }
  }, [bridge]);

  // The record is read again when the route moves to another server.
  useEffect(() => {
    void refresh();
  }, [refresh, id]);

  const server = id ? (state.servers.find((s) => s.id === id) ?? null) : null;
  return { ...state, server, refresh };
}

/** The sentence for whatever a call rejected with. */
export function errorText(t: Translate, e: unknown): string {
  return t(`admin.errors.${asAdminError(e).code}`);
}

/** `https://…` address of a server from its address choice. */
export function addressUrl(server: ServerSummary | null): string | null {
  if (!server) return null;
  if (server.publicUrl) return server.publicUrl;
  const a = server.address;
  if (!a) return null;
  if (a.kind === 'caddy') return `https://${a.domain}`;
  if (a.kind === 'external') return a.publicUrl;
  return `https://${a.lanIp}:${a.port}`;
}
