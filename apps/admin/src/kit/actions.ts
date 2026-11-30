import type { ActionId, ServerSummary } from '../bridge/types';

/** Where an action leads: a route of the page, or a call of the bridge. */
export type ActionTarget =
  | { kind: 'route'; to: string }
  | { kind: 'call'; call: 'serverRestart' | 'dockerStart' | 'serverCheck' };

/** Where an action of a card or of the Overview goes. `update` carries the version the area asks to confirm. */
export function actionTarget(action: ActionId, server: ServerSummary): ActionTarget {
  const id = encodeURIComponent(server.id);
  switch (action) {
    case 'resume':
      return { kind: 'route', to: `/add/${id}` };
    case 'update': {
      const version = server.status?.update?.version;
      return { kind: 'route', to: `/server/${id}/updates${version ? `?confirm=${encodeURIComponent(version)}` : ''}` };
    }
    case 'retryUpdate':
    case 'retryRollback':
      return { kind: 'route', to: `/server/${id}/updates` };
    case 'reenterPassword':
    case 'openAccess':
      return { kind: 'route', to: `/server/${id}/access` };
    case 'changeGoogleKey':
      return { kind: 'route', to: `/server/${id}/keys` };
    case 'retryRenewal':
    case 'seeWhy':
      return { kind: 'route', to: `/server/${id}/domain` };
    case 'restartServer':
      return { kind: 'call', call: 'serverRestart' };
    case 'startDocker':
      return { kind: 'call', call: 'dockerStart' };
    case 'recheck':
      return { kind: 'call', call: 'serverCheck' };
  }
}
