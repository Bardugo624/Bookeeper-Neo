import type { Locale } from '@bookeeper/i18n';
import { useCallback, useEffect, useId, useRef, useState } from 'react';
import { useSearchParams } from 'react-router';
import { Button, Icon, Tag } from '@bookeeper/ui/base';
import { Dialog, Select } from '@bookeeper/ui/overlays';
import {
  asAdminError,
  useBridge,
  useLiveOp,
  useServers,
  type Channel,
  type HistoryEntry,
  type LiveOp,
  type OpOutcome,
  type ReleaseInfo,
  type ServerSummary,
  type StepId,
  type TechLine,
} from '../../../bridge';
import { COPIED_MS, PageTitle, Panel, SectionTitle, StepList, TechDetails, formatDuration, headlineText } from '../../../kit';
import type { StepItem } from '../../../kit';
import techStyles from '../../../kit/TechDetails.module.css';
import { DownloadGlyph } from '../../../list/glyphs';
import { livePhase } from '../../../list/cardModel';
import { useNow } from '../../../list/useNow';
import { useLocale, useT, type Translate } from '../../../shell/i18n';
import { useServer } from '../../ServerLayout';
import { ServerGlyph } from '../overview/glyphs';
import styles from './UpdatesArea.module.css';

const UPDATE_STEPS: StepId[] = ['download', 'verify', 'snapshot', 'switch', 'health'];
const ROLLBACK_STEPS: StepId[] = ['stop', 'restore', 'restart'];
/** The steps of the way back: a failure here means the server stayed down. */
const ROLLBACK_STEP_SET = new Set<StepId>(ROLLBACK_STEPS);

/** What the last run of this page ended with. */
interface Result {
  kind: 'update' | 'rollback';
  /** The version the update aimed at; for a way back, the version it goes back to. */
  version: string;
  /** The version that ran before the update. */
  from: string | null;
  outcome: OpOutcome;
}

const PREFIX: Record<TechLine['kind'], string> = { cmd: '$ ', out: '', ok: '✓ ', err: '✗ ' };

function reportText(title: string, text: string, lines: TechLine[]): string {
  return [title, text, '', ...lines.map((l) => `${PREFIX[l.kind]}${l.text}`)].join('\n').trim();
}

/** The steps of an operation: the fixed list when there is one, with what the events say. */
function stepItems(order: StepId[], live: LiveOp, label: (id: StepId) => string): StepItem[] {
  const seen = (id: StepId) => live.steps.find((s) => s.step === id);
  const furthest = Math.max(-1, ...live.steps.map((s) => order.indexOf(s.step)));
  return order.map((id, i) => {
    const event = seen(id);
    if (!event) return { id, label: label(id), state: i < furthest ? 'done' : 'pending' };
    return { id, label: label(id), state: event.state, fraction: event.fraction };
  });
}

/** «Rapporto»: the technical lines of a failure, open from the start (the one place the kit's closed toggle is not wanted). */
function Report({ lines, label }: { lines: TechLine[]; label: string }) {
  const t = useT();
  const [open, setOpen] = useState(true);
  const id = useId();
  return (
    <div className={techStyles.wrap}>
      <button type="button" className={techStyles.toggle} aria-expanded={open} aria-controls={id} onClick={() => setOpen((v) => !v)}>
        <Icon name={open ? 'chevron-down' : 'chevron-right'} size={14} />
        {t('admin.common.technicalDetails')}
      </button>
      {open ? (
        <pre id={id} className={techStyles.log} tabIndex={0} aria-label={label}>
          {lines.length === 0 ? <span className={techStyles.empty}>{t('admin.common.noDetails')}</span> : null}
          {lines.map((line, i) => (
            <div key={i} className={techStyles.line} data-kind={line.kind}>
              {PREFIX[line.kind]}
              {line.text}
            </div>
          ))}
        </pre>
      ) : null}
    </div>
  );
}

/** «oggi, 21:02» for today and yesterday, else «29 novembre · 1 minuto». */
function whenText(t: Translate, locale: Locale, entry: HistoryEntry, now: number): string {
  const ms = Date.parse(entry.at);
  if (Number.isNaN(ms)) return '—';
  const startOfDay = (v: number) => new Date(v).setHours(0, 0, 0, 0);
  const days = Math.round((startOfDay(ms) - startOfDay(now)) / 86_400_000);
  if (days === 0 || days === -1) {
    const day = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(days, 'day');
    const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hour12: false }).format(ms);
    return t('aserver.updates.dayTime', { day, time });
  }
  const date = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(ms);
  return entry.seconds === null ? date : t('aserver.updates.dateDuration', { date, duration: formatDuration(locale, entry.seconds * 1000) });
}

/** «Aggiornamenti»: the version and its channel, the new version or what became of the last try, and the history. */
export function UpdatesArea() {
  const server = useServer();
  return server ? <Updates server={server} /> : null;
}

function Updates({ server }: { server: ServerSummary }) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const { check, reload } = useServers();
  const live = useLiveOp(server.id);
  const now = useNow();
  const [params, setParams] = useSearchParams();
  const [release, setRelease] = useState<ReleaseInfo | null>(null);
  const [history, setHistory] = useState<HistoryEntry[] | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [channel, setChannel] = useState<Channel>(server.channel);
  const [confirming, setConfirming] = useState<string | null>(params.get('confirm'));
  const [pending, setPending] = useState<{ kind: 'update' | 'rollback'; version: string } | null>(null);
  const [result, setResult] = useState<Result | null>(null);
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);

  const id = server.id;
  const status = server.status;
  const current = status?.facts.version ?? release?.current ?? null;

  const load = useCallback(() => {
    bridge.releaseInfo(id).then(
      (r) => {
        setRelease(r);
        setLoadFailed(false);
      },
      () => setLoadFailed(true),
    );
    bridge.updateHistory(id).then(setHistory, () => setHistory([]));
  }, [bridge, id]);
  useEffect(load, [load]);

  // `?confirm=<version>` (from the Overview or the list) opens the confirmation by itself.
  const asked = params.get('confirm');
  useEffect(() => {
    if (asked) setConfirming(asked);
  }, [asked]);

  function closeConfirm() {
    setConfirming(null);
    if (params.has('confirm')) {
      const next = new URLSearchParams(params);
      next.delete('confirm');
      setParams(next, { replace: true });
    }
  }

  async function execute(kind: 'update' | 'rollback', version: string) {
    live.reset();
    setResult(null);
    setPending({ kind, version });
    const from = current;
    let outcome: OpOutcome;
    try {
      outcome = kind === 'update' ? await bridge.updateRun(id, version) : await bridge.rollbackRetry(id);
    } catch (e) {
      const error = asAdminError(e);
      outcome = { ok: false, error: error.code, step: null, rolledBack: false, detail: error.detail };
    }
    setResult({ kind, version, from, outcome });
    setPending(null);
    await check(id);
    load();
  }

  function run(version: string) {
    closeConfirm();
    void execute('update', version);
  }

  async function chooseChannel(next: string) {
    const value = next as Channel;
    setChannel(value);
    try {
      await bridge.serverSetChannel(id, value);
    } catch {
      setChannel(server.channel);
      return;
    }
    load();
    void reload();
  }

  async function copyReport(text: string) {
    try {
      await bridge.copyText(text);
    } catch {
      return;
    }
    setCopied(true);
    clearTimeout(timer.current);
    timer.current = setTimeout(() => setCopied(false), COPIED_MS);
  }

  const problems = status?.problems ?? [];
  const rolledBackProblem = problems.find((p) => p.id === 'updateRolledBack');
  const rollbackFailedProblem = problems.find((p) => p.id === 'rollbackFailed');
  const latest = release?.latest && release.latest.version !== current ? release.latest : null;

  const statusWorking = status?.headline.key === 'working';
  const running =
    pending !== null || (result === null && ((live.op !== null && livePhase(live) === 'running') || (live.op === null && statusWorking)));
  const statusOp = status?.headline.key === 'working' ? status.headline.params.op : undefined;
  const runningKind = pending?.kind ?? ((live.op ?? statusOp) === 'rollback' ? 'rollback' : 'update');
  const runningVersion =
    pending?.version ?? String((status?.headline.key === 'working' ? status.headline.params.version : undefined) ?? latest?.version ?? status?.update?.version ?? '');

  const subtitle = current
    ? t('aserver.updates.subtitle', { version: current, channel: t(`aserver.updates.channel.${channel}`) })
    : t('aserver.updates.subtitleNoVersion', { channel: t(`aserver.updates.channel.${channel}`) });

  // What the page says about the last try, from this page's own run or else from the status.
  const failure = result && !result.outcome.ok ? result.outcome : null;
  const rollbackFailed =
    (failure && !failure.rolledBack && (result?.kind === 'rollback' || (failure.step !== null && ROLLBACK_STEP_SET.has(failure.step)))) ||
    (result === null && rollbackFailedProblem !== undefined);
  const rolledBack = (failure?.rolledBack ?? false) || (result === null && !rollbackFailedProblem && rolledBackProblem !== undefined);
  const failedOther = failure !== null && !rollbackFailed && !rolledBack;

  const retryVersion =
    result?.kind === 'update' ? result.version : String(rolledBackProblem?.params.to ?? latest?.version ?? status?.update?.version ?? '');
  const reasonCode = failure?.error ?? null;

  function renderRunning() {
    const label = (stepId: StepId) => (runningKind === 'update' ? t(`aserver.updates.steps.${stepId}`) : t(`admin.steps.${stepId}`));
    const title = headlineText(t, locale, { key: 'working', params: { op: runningKind, version: runningVersion } }, now);
    return (
      <Panel as="section" className={styles.card} aria-busy="true" aria-label={title}>
        <h2 className={styles.cardTitle}>{title}</h2>
        <StepList steps={stepItems(runningKind === 'update' ? UPDATE_STEPS : ROLLBACK_STEPS, live, label)} />
        <TechDetails lines={live.lines} />
      </Panel>
    );
  }

  function renderResult() {
    if (result?.outcome.ok) {
      const done = result.kind === 'update';
      return (
        <Panel as="section" className={styles.notice}>
          <span className={styles.icon} data-tone="ok">
            <Icon name="check" size={20} />
          </span>
          <div className={styles.body}>
            <h2 className={styles.cardTitle}>
              {t(done ? 'aserver.updates.doneTitle' : 'aserver.updates.rollbackDoneTitle', { version: result.version })}
            </h2>
            <p className={styles.text}>{t(done ? 'aserver.updates.doneText' : 'aserver.updates.rollbackDoneText')}</p>
          </div>
        </Panel>
      );
    }

    if (rollbackFailed) {
      const version = String(rollbackFailedProblem?.params.version ?? result?.from ?? current ?? '');
      const attempted = (result?.kind === 'update' ? result.version : null) ?? latest?.version ?? status?.update?.version ?? null;
      const title = t('admin.status.rollbackFailed', { version });
      const text = attempted
        ? t('aserver.updates.rollbackFailed.text', { to: attempted })
        : t('aserver.updates.rollbackFailed.textNoCopy');
      return (
        <Panel as="section" className={styles.card}>
          <div className={styles.notice}>
            <span className={styles.icon} data-tone="warn">
              <ServerGlyph name="undo" size={20} />
            </span>
            <div className={styles.body}>
              <h2 className={styles.cardTitle}>{title}</h2>
              <p className={styles.text}>{text}</p>
              <div className={styles.buttons}>
                <Button variant="primary" onClick={() => void execute('rollback', version)}>
                  {t('admin.actions.retryRollback')}
                </Button>
              </div>
            </div>
          </div>
          <TechDetails lines={live.lines} />
        </Panel>
      );
    }

    if (rolledBack || failedOther) {
      const to = retryVersion;
      const from = String(result?.from ?? rolledBackProblem?.params.from ?? current ?? '');
      const title = rolledBack ? t('aserver.updates.rolledBack.title', { to }) : t('aserver.updates.failed.title');
      const reason =
        reasonCode && reasonCode !== 'health_timeout' ? t(`admin.errors.${reasonCode}`) : t('aserver.updates.rolledBack.reasonTimeout');
      const text = rolledBack
        ? t('aserver.updates.rolledBack.text', { reason, from })
        : reasonCode
          ? t(`admin.errors.${reasonCode}`)
          : '';
      const report = reportText(title, text, live.lines);
      return (
        <Panel as="section" className={styles.card}>
          <div className={styles.notice}>
            <span className={styles.icon} data-tone="warn">
              <ServerGlyph name="undo" size={20} />
            </span>
            <div className={styles.body}>
              <h2 className={styles.cardTitle}>{title}</h2>
              <p className={styles.text}>{text}</p>
              <div className={styles.buttons}>
                <Button variant="primary" disabled={!to} onClick={() => setConfirming(to)}>
                  <ServerGlyph name="refresh" size={16} />
                  {t('aserver.updates.retry')}
                </Button>
                <Button variant="ghost" onClick={() => void copyReport(report)} aria-live="polite">
                  {t(copied ? 'aserver.updates.reportCopied' : 'aserver.updates.copyReport')}
                </Button>
              </div>
            </div>
          </div>
          <Report lines={live.lines} label={t('aserver.updates.report')} />
        </Panel>
      );
    }

    if (latest) {
      const date = Number.isNaN(Date.parse(latest.pubDate))
        ? ''
        : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', year: 'numeric' }).format(Date.parse(latest.pubDate));
      return (
        <Panel as="section" className={styles.card}>
          <div className={styles.notice}>
            <span className={styles.icon} data-tone="ok">
              <DownloadGlyph size={20} />
            </span>
            <div className={styles.body}>
              <h2 className={styles.cardTitle}>{t('aserver.updates.newTitle', { version: latest.version })}</h2>
              {date ? <p className={styles.date}>{date}</p> : null}
              {latest.notes ? <p className={styles.notes}>{latest.notes}</p> : null}
              <div className={styles.buttons}>
                <Button variant="primary" onClick={() => setConfirming(latest.version)}>
                  {t('aserver.updates.newButton', { version: latest.version })}
                </Button>
              </div>
            </div>
          </div>
        </Panel>
      );
    }

    if (release || loadFailed) {
      return (
        <Panel as="section" className={styles.notice}>
          <span className={styles.icon} data-tone={loadFailed ? 'warn' : 'ok'}>
            <Icon name={loadFailed ? 'alert' : 'check'} size={20} />
          </span>
          <div className={styles.body}>
            <h2 className={styles.cardTitle}>{loadFailed ? t('aserver.updates.error') : t('aserver.updates.upToDate')}</h2>
            {loadFailed ? null : <p className={styles.text}>{t('aserver.updates.upToDateText')}</p>}
          </div>
        </Panel>
      );
    }
    return null;
  }

  const confirmVersion = confirming ?? '';

  return (
    <div className={styles.page}>
      <PageTitle
        title={t('admin.views.updates')}
        subtitle={subtitle}
        actions={
          <Select
            aria-label={t('aserver.updates.channelLabel')}
            value={channel}
            onValueChange={(v) => void chooseChannel(v)}
            disabled={running}
            options={[
              { value: 'stable', label: t('aserver.updates.channelOption.stable') },
              { value: 'beta', label: t('aserver.updates.channelOption.beta') },
            ]}
          />
        }
      />

      <div className={styles.stack}>{running ? renderRunning() : renderResult()}</div>

      {history && history.length > 0 ? (
        <section className={styles.history}>
          <SectionTitle>{t('aserver.updates.history')}</SectionTitle>
          <Panel className={styles.rows}>
            {history.slice(0, 10).map((entry, i) => (
              <div key={`${entry.at}-${i}`} className={styles.row}>
                <Tag tone={entry.result === 'ok' ? 'primary' : entry.result === 'external' ? 'neutral' : 'warn'}>
                  {t(`aserver.updates.result.${entry.result}`)}
                </Tag>
                <span className={styles.versions}>{entry.from ? `${entry.from} → ${entry.to}` : `→ ${entry.to}`}</span>
                <span className={styles.when}>{whenText(t, locale, entry, now)}</span>
              </div>
            ))}
          </Panel>
        </section>
      ) : null}

      <Dialog
        open={confirming !== null && !running}
        onOpenChange={(open) => !open && closeConfirm()}
        title={t('aserver.updates.confirmTitle', { version: confirmVersion })}
        description={t('aserver.updates.confirmText')}
        closeLabel={t('admin.common.close')}
        footer={
          <>
            <Button variant="ghost" onClick={closeConfirm}>
              {t('admin.common.cancel')}
            </Button>
            <Button variant="primary" onClick={() => run(confirmVersion)}>
              {t('aserver.updates.confirmAction')}
            </Button>
          </>
        }
      />
    </div>
  );
}
