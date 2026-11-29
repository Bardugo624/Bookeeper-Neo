import type { SettingsSection } from '../../types';
import { LookupSection } from './LookupSection';

export const section: SettingsSection = {
  id: 'lookup',
  labelKey: 'settings.sections.lookup',
  icon: 'search',
  order: 55,
  element: <LookupSection />,
  // Desktop only: the phone has no settings page.
  visible: ({ platform }) => platform === 'tauri',
};
