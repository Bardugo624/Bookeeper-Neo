import { useParams } from 'react-router';
import { useServers, type ServerSummary } from '../../../bridge';

/** The server of the route `/server/:id/…`; null while the list loads, or when it isn't there. */
export function useCurrentServer(): { id: string; server: ServerSummary | null } {
  const { id = '' } = useParams();
  const { servers } = useServers();
  return { id, server: servers.find((s) => s.id === id) ?? null };
}
