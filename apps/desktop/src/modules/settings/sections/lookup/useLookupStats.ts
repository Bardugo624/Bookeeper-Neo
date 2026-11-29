import { useQuery } from '@tanstack/react-query';
import { useClient, useSession } from '../../../../session';

export function useLookupStats() {
  const client = useClient();
  const connectionId = useSession((s) => s.connection?.id);
  return useQuery({ queryKey: ['lookup-stats', connectionId], retry: false, queryFn: () => client.lookupStats() });
}
