import { useT } from '../../../shell/i18n';

/** Stub: the task that owns this view fills it in; the name and the export stay. */
export function UpdatesArea() {
  const t = useT();
  return (
    <section>
      <h1>{t('admin.views.updates')}</h1>
    </section>
  );
}
