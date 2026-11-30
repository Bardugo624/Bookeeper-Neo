import { Outlet } from 'react-router';
import { useT } from '../shell/i18n';

/** Stub: the task that owns this view fills it in; the name and the export stay. */
export function ServerLayout() {
  const t = useT();
  return (
    <section>
      <h1>{t('admin.views.serverLayout')}</h1>
      <Outlet />
    </section>
  );
}
