import { useMemo } from 'react';
import { createHashRouter, Navigate, RouterProvider, useParams, type RouteObject } from 'react-router';
import { ToastProvider, TooltipProvider } from '@bookeeper/ui/overlays';
import { useBridge } from '../bridge';
import { ConnectWizard } from '../install/ConnectWizard';
import { InstallWizard } from '../install/InstallWizard';
import { ServersView } from '../list/ServersView';
import { ServerLayout } from '../server/ServerLayout';
import { AccessArea } from '../server/areas/access/AccessArea';
import { DomainArea } from '../server/areas/domain/DomainArea';
import { KeysArea } from '../server/areas/keys/KeysArea';
import { LogsArea } from '../server/areas/logs/LogsArea';
import { OverviewArea } from '../server/areas/overview/OverviewArea';
import { PeopleArea } from '../server/areas/people/PeopleArea';
import { ServerSettingsArea } from '../server/areas/settings/ServerSettingsArea';
import { UpdatesArea } from '../server/areas/updates/UpdatesArea';
import { Shell } from '../shell/Shell';
import { useT } from '../shell/i18n';
import { useTheme } from './useTheme';

/** An unknown area (or none) of a server goes to its overview. */
function ToOverview() {
  const { id = '' } = useParams();
  return <Navigate to={`/server/${encodeURIComponent(id)}/overview`} replace />;
}

export const routes: RouteObject[] = [
  {
    element: <Shell />,
    children: [
      { path: '/', element: <ServersView /> },
      { path: '/add', element: <InstallWizard /> },
      { path: '/add/:id', element: <InstallWizard /> },
      { path: '/connect', element: <ConnectWizard /> },
      { path: '/connect/:id', element: <ConnectWizard /> },
      {
        path: '/server/:id',
        element: <ServerLayout />,
        children: [
          { index: true, element: <ToOverview /> },
          { path: 'overview', element: <OverviewArea /> },
          { path: 'updates', element: <UpdatesArea /> },
          { path: 'people', element: <PeopleArea /> },
          { path: 'keys', element: <KeysArea /> },
          { path: 'domain', element: <DomainArea /> },
          { path: 'access', element: <AccessArea /> },
          { path: 'logs', element: <LogsArea /> },
          { path: 'settings', element: <ServerSettingsArea /> },
          { path: '*', element: <ToOverview /> },
        ],
      },
      { path: '*', element: <Navigate to="/" replace /> },
    ],
  },
];

/** The hash router over the routes of the contract, inside the providers every view uses. */
export function App() {
  const t = useT();
  const router = useMemo(() => createHashRouter(routes), []);
  useTheme(useBridge().forcedTheme);
  return (
    <TooltipProvider>
      <ToastProvider closeLabel={t('admin.common.close')}>
        <RouterProvider router={router} />
      </ToastProvider>
    </TooltipProvider>
  );
}
