import { render, type RenderResult } from '@testing-library/react';
import { TooltipProvider } from '@bookeeper/ui/overlays';
import type { Locale } from '@bookeeper/i18n';
import type { ReactElement } from 'react';
import { createMemoryRouter, RouterProvider, type RouteObject } from 'react-router';
import { BridgeProvider } from '../bridge/hooks';
import { createMockBridge, emptyMockData, type MockBridge, type MockData } from '../bridge/mock';
import { LocaleProvider } from './i18n';

export interface Harness extends RenderResult {
  bridge: MockBridge;
}

/** Renders `ui` with the language, the mock bridge and the tooltips it needs. */
export function renderWithBridge(
  ui: ReactElement,
  opts: { data?: Partial<MockData>; locale?: Locale; bridge?: MockBridge } = {},
): Harness {
  const bridge = opts.bridge ?? createMockBridge({ ...emptyMockData(), ...opts.data });
  const result = render(
    <LocaleProvider locale={opts.locale ?? 'it'}>
      <BridgeProvider bridge={bridge}>
        <TooltipProvider>{ui}</TooltipProvider>
      </BridgeProvider>
    </LocaleProvider>,
  );
  return Object.assign(result, { bridge });
}

/** Renders `routes` at `path`, in a memory router. */
export function renderRoutes(routes: RouteObject[], path: string, opts: { data?: Partial<MockData> } = {}): Harness {
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  return renderWithBridge(<RouterProvider router={router} />, opts);
}
