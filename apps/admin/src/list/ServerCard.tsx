import { useEffect, useRef, useState } from 'react';
import { Link, useNavigate } from 'react-router';
import { Button, Icon } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import { FillBar } from '@bookeeper/ui/book';
import { useBridge, useLiveOp, useServers, type ServerSummary } from '../bridge';
import { asAdminError } from '../bridge/errors';
import { actionTarget } from '../kit/actions';
import { StatusDot } from '../kit';
import { useLocale, useT } from '../shell/i18n';
import { cardModel, livePhase, type ButtonSpec } from './cardModel';
import { CloudGlyph, DownloadGlyph } from './glyphs';
import styles from './ServerCard.module.css';
import { useNow } from './useNow';
import { useSwap } from './useSwap';

export interface ServerCardProps {
  server: ServerSummary;
  /** Tells the list whether a live operation runs here, for its summary line. */
  onWorkingChange?: (id: string, working: boolean) => void;
}

/** Where a VPS is: its domain when it has one, else its address. */
function host(server: ServerSummary): string {
  const fromUrl = server.publicUrl?.replace(/^https?:\/\//, '').replace(/[/#?].*$/, '');
  return fromUrl || server.vps?.host || '';
}

/** One server: the dot, the name, where it is, a sentence, four facts and the action that fits. */
export function ServerCard({ server, onWorkingChange }: ServerCardProps) {
  const t = useT();
  const locale = useLocale();
  const navigate = useNavigate();
  const bridge = useBridge();
  const { check, reload } = useServers();
  const live = useLiveOp(server.id);
  const now = useNow();
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  const model = cardModel(server, { t, locale, now, live });
  const phase = livePhase(live);
  const working = model.kind === 'working';

  useEffect(() => {
    onWorkingChange?.(server.id, working);
    return () => onWorkingChange?.(server.id, false);
  }, [onWorkingChange, server.id, working]);

  // When the operation ends the status is read again, and then the events are forgotten: the facts change under the eyes.
  const resetLive = useRef(live.reset);
  resetLive.current = live.reset;
  useEffect(() => {
    if (phase !== 'finished') return;
    void check(server.id).finally(() => resetLive.current());
  }, [phase, check, server.id]);

  const phraseSwaps = useSwap(model.phrase);
  const factsSignature = model.facts.map((f) => `${f.label}=${f.value}`).join('|');
  const factsSwaps = useSwap(factsSignature);

  const inside = `/server/${encodeURIComponent(server.id)}/overview`;
  const goTo = (path: string) => void navigate(path);

  async function run(spec: ButtonSpec) {
    switch (spec.id) {
      case 'follow':
        return goTo(inside);
      case 'news':
        return goTo(`/server/${encodeURIComponent(server.id)}/updates`);
      case 'log':
        return goTo(`/server/${encodeURIComponent(server.id)}/logs`);
      case 'abandon':
        return setConfirming(true);
      default: {
        const target = actionTarget(spec.id, server);
        if (target.kind === 'route') return goTo(target.to);
        setBusy(true);
        try {
          if (target.call === 'serverRestart') await bridge.serverRestart(server.id);
          else if (target.call === 'dockerStart') await bridge.dockerStart();
          await check(server.id);
        } catch {
          // The status stays as it was; the next check says what happened.
        } finally {
          setBusy(false);
        }
      }
    }
  }

  async function abandon() {
    setConfirming(false);
    setFailure(null);
    try {
      await bridge.installAbandon(server.id);
    } catch (e) {
      setFailure(t(`admin.errors.${asAdminError(e).code}`));
    } finally {
      await reload();
    }
  }

  const where =
    server.place === 'local' ? (
      <>
        <Icon name="monitor" size={14} />
        {t('alist.card.thisComputer')}
      </>
    ) : (
      <>
        <CloudGlyph />
        {host(server)}
      </>
    );

  return (
    <article className={styles.card} data-warn={model.warn || undefined} data-kind={model.kind} aria-busy={working || undefined}>
      <header className={styles.head}>
        <StatusDot tone={model.tone} />
        <h2 className={styles.name}>
          <Link to={inside} className={styles.link} aria-label={t('alist.card.link', { name: server.name, state: model.phrase })}>
            {server.name}
          </Link>
        </h2>
      </header>
      <p className={styles.where}>{where}</p>

      <p key={`p${phraseSwaps}`} className={styles.phrase} data-swap={phraseSwaps > 0 || undefined} data-warn={model.warn || undefined}>
        {model.phrase}
      </p>

      {model.stepLine !== null && model.fraction !== null ? (
        <div className={styles.progress}>
          <p className={styles.step} aria-live="polite">
            {model.stepLine}
          </p>
          <FillBar value={model.fraction} tone="ok" label={model.phrase} />
        </div>
      ) : null}

      {model.facts.length > 0 ? (
        <dl key={`f${factsSwaps}`} className={styles.facts} data-swap={factsSwaps > 0 || undefined}>
          {model.facts.map((f) => (
            <div key={f.label} className={styles.fact}>
              <dt>{f.label}</dt>
              <dd>{f.value}</dd>
            </div>
          ))}
        </dl>
      ) : null}

      {failure ? (
        <p className={styles.phrase} data-warn role="alert">
          {failure}
        </p>
      ) : null}

      <footer className={styles.foot}>
        {model.buttons.map((b) => (
          <Button key={b.id} size="sm" variant={b.variant} disabled={busy && b.variant !== 'ghost'} onClick={() => void run(b)}>
            {b.icon === 'download' ? <DownloadGlyph /> : b.icon === 'power' ? <Icon name="power" size={14} /> : null}
            {b.label}
          </Button>
        ))}
        {model.checked ? <span className={styles.checked}>{model.checked}</span> : null}
      </footer>

      <Dialog
        open={confirming}
        onOpenChange={setConfirming}
        tone="danger"
        title={t('alist.card.abandonTitle')}
        description={t('alist.card.abandonText', { name: server.name })}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirming(false)}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="danger" onClick={() => void abandon()}>
              {t('alist.card.abandon')}
            </Button>
          </>
        }
      />
    </article>
  );
}
