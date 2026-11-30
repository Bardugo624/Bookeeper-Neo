import type { MobileModule } from '../../app/types';
import { SetupRoute } from './SetupRoute';

export const module: MobileModule = {
  id: 'setup',
  routes: [],
  public: [{ path: '/setup', element: <SetupRoute /> }],
};
