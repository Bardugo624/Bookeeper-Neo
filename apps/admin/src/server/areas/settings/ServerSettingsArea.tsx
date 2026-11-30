import { useEffect, useRef, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router';
import { Button, DangerAction, DangerZone, Field, Input } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { asAdminError, useBridge, useServers, type ServerSummary } from '../../../bridge';
import { PageTitle, Panel } from '../../../kit';
import { useT } from '../../../shell/i18n';
import { useServer } from '../../ServerLayout';
import styles from './ServerSettingsArea.module.css';

type Confirm = 'forget' | 'uninstall' | null;

/** «Impostazioni del server»: the name in the list, and at the bottom the danger zone. */
export function ServerSettingsArea() {
  const server = useServer();
  return server ? <Settings server={server} /> : null;
}

function Settings({ server }: { server: ServerSummary }) {
  const t = useT();
  const bridge = useBridge();
  const navigate = useNavigate();
  const { reload } = useServers();
  const [params, setParams] = useSearchParams();
  const [name, setName] = useState(server.name);
  const [nameError, setNameError] = useState<string | null>(null);
  const canUninstall = server.origin === 'installed';
  const [confirm, setConfirm] = useState<Confirm>(() => {
    const c = params.get('confirm');
    return c === 'forget' || (c === 'uninstall' && canUninstall) ? c : null;
  });
  const [deleteData, setDeleteData] = useState(false);
  const renaming = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // `?confirm=uninstall` (or `forget`) opens that confirmation by itself.
  const asked = params.get('confirm');
  useEffect(() => {
    if (asked === 'forget' || (asked === 'uninstall' && canUninstall)) setConfirm(asked);
  }, [asked]);

  async function rename() {
    if (renaming.current) return;
    const next = name.trim();
    if (!next) {
      setName(server.name);
      return;
    }
    if (next === server.name) return;
    renaming.current = true;
    try {
      await bridge.serverRename(server.id, next);
      setNameError(null);
      await reload();
    } catch (e) {
      setName(server.name);
      setNameError(t(`admin.errors.${asAdminError(e).code}`));
    } finally {
      renaming.current = false;
    }
  }

  function close() {
    if (busy) return;
    setConfirm(null);
    setDeleteData(false);
    setError(null);
    if (params.has('confirm')) {
      const next = new URLSearchParams(params);
      next.delete('confirm');
      setParams(next, { replace: true });
    }
  }

  async function finish() {
    await reload();
    void navigate('/', { replace: true });
  }

  async function forget() {
    setBusy(true);
    try {
      await bridge.serverForget(server.id);
      await finish();
    } catch (e) {
      setError(t(`admin.errors.${asAdminError(e).code}`));
      setBusy(false);
    }
  }

  async function uninstall() {
    setBusy(true);
    setError(null);
    try {
      const outcome = await bridge.serverUninstall(server.id, deleteData);
      if (outcome.ok) return await finish();
      setError(t(`admin.errors.${outcome.error}`));
    } catch (e) {
      setError(t(`admin.errors.${asAdminError(e).code}`));
    }
    setBusy(false);
  }

  const caddy = server.address?.kind === 'caddy';
  const where = server.place === 'local' ? 'Local' : 'Vps';
  const people = server.status?.facts.people ?? null;

  return (
    <div className={styles.page}>
      <PageTitle title={t('admin.views.serverSettings')} subtitle={server.name} />

      <div className={styles.stack}>
        <Panel as="section">
          <Field label={t('aserver.settings.name')} error={nameError ?? undefined}>
            <Input
              value={name}
              maxLength={60}
              onChange={(e) => setName(e.target.value)}
              onBlur={() => void rename()}
              onKeyDown={(e) => {
                if (e.key === 'Enter') void rename();
              }}
            />
          </Field>
        </Panel>

        <DangerZone title={t('aserver.settings.dangerTitle')} description={t('aserver.settings.dangerText')} headingLevel="h2">
          <DangerAction
            title={t('aserver.settings.forget.title')}
            consequence={t('aserver.settings.forget.consequence')}
            action={
              <Button variant="danger" onClick={() => setConfirm('forget')}>
                {t('aserver.settings.forget.title')}
              </Button>
            }
          />
          {canUninstall ? (
            <DangerAction
              title={t('aserver.settings.uninstall.title')}
              consequence={t('aserver.settings.uninstall.consequence')}
              action={
                <Button variant="danger" onClick={() => setConfirm('uninstall')}>
                  {t('aserver.settings.uninstall.title')}
                </Button>
              }
            />
          ) : null}
        </DangerZone>
      </div>

      <Dialog
        open={confirm === 'forget'}
        onOpenChange={(open) => !open && close()}
        tone="danger"
        title={t('aserver.settings.forget.dialogTitle', { name: server.name })}
        description={t('aserver.settings.forget.dialogText')}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" disabled={busy} onClick={close}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="danger" loading={busy} loadingLabel={t('aserver.settings.forget.confirm')} onClick={() => void forget()}>
              {t('aserver.settings.forget.confirm')}
            </Button>
          </>
        }
      >
        {error ? (
          <p role="alert" className={styles.error}>
            {error}
          </p>
        ) : null}
      </Dialog>

      <Dialog
        open={confirm === 'uninstall'}
        onOpenChange={(open) => !open && close()}
        tone="danger"
        title={t(`aserver.settings.uninstall.dialogTitle${where}`)}
        description={`${t(caddy ? 'aserver.settings.uninstall.stopCaddy' : 'aserver.settings.uninstall.stopPlain')} ${t(`aserver.settings.uninstall.keep${where}`)}`}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" autoFocus disabled={busy} onClick={close}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="danger" loading={busy} loadingLabel={t('aserver.settings.uninstall.busy')} onClick={() => void uninstall()}>
              {t('aserver.settings.uninstall.confirm')}
            </Button>
          </>
        }
      >
        <label className={styles.choice}>
          <input type="checkbox" className={styles.box} checked={deleteData} disabled={busy} onChange={(e) => setDeleteData(e.target.checked)} />
          <span>
            <span className={styles.choiceTitle}>{t('aserver.settings.uninstall.deleteData')}</span>
            <span className={styles.choiceText}>
              {people !== null
                ? t('aserver.settings.uninstall.deleteDataText', { count: people })
                : t('aserver.settings.uninstall.deleteDataTextNoCount')}
            </span>
          </span>
        </label>
        {error ? (
          <p role="alert" className={styles.error}>
            {error}
          </p>
        ) : null}
      </Dialog>
    </div>
  );
}
