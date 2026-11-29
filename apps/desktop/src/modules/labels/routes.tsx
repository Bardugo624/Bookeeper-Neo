import type { AppModule } from '../../app';
import { LabelsPage } from './LabelsPage';
import { useCanWriteLabels, useLabelsCount } from './useLabelsQueue';

export const module: AppModule = {
  id: 'labels',
  nav: {
    labelKey: 'labels.nav',
    icon: 'tags',
    to: '/labels',
    group: 'main',
    order: 25,
    useBadge: useLabelsCount,
    badgeLabelKey: 'labels.badge',
    badgeTone: 'accent',
    useVisible: useCanWriteLabels,
  },
  routes: [{ path: '/labels', element: <LabelsPage /> }],
};
