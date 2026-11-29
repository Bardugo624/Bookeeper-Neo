import { roleCan } from '../../../../kit';
import type { SettingsSection } from '../../types';
import { LookupSection } from './LookupSection';

export const section: SettingsSection = {
  id: 'lookup',
  labelKey: 'settings.sections.lookup',
  icon: 'search',
  order: 55,
  element: <LookupSection />,
  // Whoever can write books can read how the sources perform; guests cannot.
  visible: ({ role }) => roleCan(role, 'write'),
};
