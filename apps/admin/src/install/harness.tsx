import { createMemoryRouter, RouterProvider, useLocation } from 'react-router';
import { createMockBridge, type MockBridge, type MockData } from '../bridge/mock';
import { emptyMockData } from '../bridge/mock';
import { renderWithBridge, type Harness } from '../shell/testing';
import { ConnectWizard } from './ConnectWizard';
import { InstallWizard } from './InstallWizard';

function Where() {
  return <p data-testid="where">{useLocation().pathname}</p>;
}

/** Renders the two wizards and a marker for any other route, at `path`. */
export function renderWizard(path: string, data: Partial<MockData> = {}, bridge?: MockBridge): Harness {
  const router = createMemoryRouter(
    [
      { path: '/add', element: <InstallWizard /> },
      { path: '/add/:id', element: <InstallWizard /> },
      { path: '/connect', element: <ConnectWizard /> },
      { path: '/connect/:id', element: <ConnectWizard /> },
      { path: '*', element: <Where /> },
    ],
    { initialEntries: [path] },
  );
  const mock = bridge ?? createMockBridge({ ...emptyMockData(), ...data });
  return renderWithBridge(<RouterProvider router={router} />, { bridge: mock });
}
