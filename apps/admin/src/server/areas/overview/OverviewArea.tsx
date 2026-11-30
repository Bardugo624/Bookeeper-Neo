import { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router';
import { Button, Icon, Tag, type IconName } from '@bookeeper/ui/base';
import { useBridge, useLiveOp, useServers, type JournalEntry, type Problem, type ProblemId, type ServerSummary } from '../../../bridge';
import { CopyField, PageTitle, Panel, SectionTitle, StepList, TechDetails, headlineText, problemText } from '../../../kit';
import { actionTarget } from '../../../kit/actions';
import { DownloadGlyph } from '../../../list/glyphs';
import { livePhase } from '../../../list/cardModel';
import { useNow } from '../../../list/useNow';
import { useLocale, useT, type Translate } from '../../../shell/i18n';
import { useServer } from '../../ServerLayout';
import { ServerGlyph, type GlyphName } from './glyphs';
import styles from './OverviewArea.module.css';

type RowIcon = IconName | GlyphName;

const BASE_ICONS = new Set<string>(['power', 'server', 'users', 'alert', 'search']);

function RowGlyph({ name, size = 18 }: { name: RowIcon; size?: number }) {
  return BASE_ICONS.has(name) ? <Icon name={name as IconName} size={size} /> : <ServerGlyph name={name as GlyphName} size={size} />;
}

const PROBLEM_ICON: Record<ProblemId, RowIcon> = {
  installHalf: 'alert',
  rollbackFailed: 'undo',
  vpsDown: 'server',
  serverStopped: 'power',
  dockerOff: 'power',
  keyRefused: 'key',
  hostKeyChanged: 'key',
  updateRolledBack: 'undo',
  certExpiring: 'shield',
  googleInvalid: 'key',
  diskLow: 'drive',
  googleQuota: 'key',
};

/** The second button of a problem, where it helps: what to look at, or the technical lines. */
const SECOND_BUTTON: Partial<Record<ProblemId, { label: 'check' | 'details'; area: string }>> = {
  certExpiring: { label: 'check', area: 'domain' },
  hostKeyChanged: { label: 'check', area: 'access' },
  vpsDown: { label: 'check', area: 'access' },
  serverStopped: { label: 'details', area: 'logs' },
  rollbackFailed: { label: 'details', area: 'updates' },
  updateRolledBack: { label: 'details', area: 'updates' },
  installHalf: { label: 'details', area: 'logs' },
};

const SPOKEN_MAX = 10;

function subtitle(t: Translate, server: ServerSummary): string {
  const status = server.status;
  if (!status) return t('aserver.overview.subtitle.checking');
  const count = status.problems.length;
  if (count === 0) return t('aserver.overview.subtitle.allGood');
  const n = count <= SPOKEN_MAX ? t(`aserver.numbers.${count}`) : String(count);
  return t(`aserver.overview.${'subtitleProblems'}`, { count, n });
}

function gigabytes(locale: string, bytes: number): string {
  return new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(bytes / 1e9);
}

interface RestRow {
  key: string;
  icon: RowIcon;
  label: string;
  value: string;
}

/** The row of «Il resto va bene» that a problem takes over: it is in «Da sistemare», not here. */
const PROBLEM_ROW: Partial<Record<ProblemId, string>> = {
  certExpiring: 'https',
  googleInvalid: 'google',
  googleQuota: 'google',
  serverStopped: 'server',
  vpsDown: 'server',
  keyRefused: 'ssh',
  hostKeyChanged: 'ssh',
  diskLow: 'disk',
};

function restRows(server: ServerSummary, t: Translate, locale: string, now: number): RestRow[] {
  const f = server.status?.facts;
  if (!f) return [];
  const rows: RestRow[] = [];
  const taken = new Set(server.status?.problems.map((p) => PROBLEM_ROW[p.id]));
  if (f.runningSince && f.version) {
    const since = Date.parse(f.runningSince);
    const days = Math.max(0, Math.floor((now - (Number.isNaN(since) ? now : since)) / 86_400_000));
    const hours = Math.max(0, Math.floor((now - (Number.isNaN(since) ? now : since)) / 3_600_000));
    const duration =
      days >= 1
        ? new Intl.NumberFormat(locale, { style: 'unit', unit: 'day', unitDisplay: 'long' }).format(days)
        : new Intl.NumberFormat(locale, { style: 'unit', unit: 'hour', unitDisplay: 'long' }).format(Math.max(1, hours));
    rows.push({ key: 'server', icon: 'power', label: t('admin.facts.server'), value: t('aserver.overview.runningSince', { duration, version: f.version }) });
  } else if (f.version) {
    rows.push({ key: 'server', icon: 'power', label: t('admin.facts.server'), value: f.version });
  }
  if (f.httpsUntil && !Number.isNaN(Date.parse(f.httpsUntil))) {
    const date = new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(Date.parse(f.httpsUntil));
    rows.push({ key: 'https', icon: 'shield', label: t('admin.facts.https'), value: t('admin.facts.httpsUntil', { date }) });
  }
  if (f.diskFreeBytes !== null && f.diskTotalBytes !== null) {
    rows.push({
      key: 'disk',
      icon: 'drive',
      label: t('admin.facts.disk'),
      value: t('admin.facts.diskFree', { free: `${gigabytes(locale, f.diskFreeBytes)} GB`, total: gigabytes(locale, f.diskTotalBytes) }),
    });
  }
  if (f.google !== 'unknown') rows.push({ key: 'google', icon: 'search', label: t('admin.facts.google'), value: t(`admin.google.${f.google}`) });
  if (f.ssh) {
    rows.push({
      key: 'ssh',
      icon: 'terminal',
      label: t('admin.facts.ssh'),
      value: f.ssh === 'thisKey' ? t('aserver.overview.sshThisKey') : t('admin.facts.sshRefused'),
    });
  }
  if (f.people !== null) {
    const people = t(`admin.facts.${'peopleCount'}`, { count: f.people });
    const invites = f.pendingInvites ? t(`aserver.overview.${'invitesPending'}`, { count: f.pendingInvites }) : null;
    rows.push({ key: 'people', icon: 'users', label: t('admin.facts.people'), value: invites ? `${people} · ${invites}` : people });
  }
  return rows.filter((row) => !taken.has(row.key));
}

/** One line of the journal: the sentence for its kind, with the version when the entry has one. */
function journalText(t: Translate, entry: JournalEntry): string {
  const p = entry.params;
  if (entry.kind === 'updated' && p.to) return t('aserver.overview.journal.updatedTo', { to: String(p.to) });
  if (entry.kind === 'rolledBack' && p.from) return t('aserver.overview.journal.rolledBackTo', { from: String(p.from) });
  return t(`aserver.overview.journal.${entry.kind}`);
}

function journalWhen(t: Translate, locale: string, iso: string, now: number): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return '';
  const startOfDay = (v: number) => new Date(v).setHours(0, 0, 0, 0);
  const days = Math.round((startOfDay(ms) - startOfDay(now)) / 86_400_000);
  const day =
    days === 0 || days === -1
      ? new Intl.RelativeTimeFormat(locale, { numeric: 'auto' }).format(days, 'day')
      : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long' }).format(ms);
  const time = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit', hour12: false }).format(ms);
  return t('aserver.updates.dayTime', { day, time });
}

/** «Panoramica»: what to fix, what is new, the last actions, and how the rest is. */
export function OverviewArea() {
  const server = useServer();
  return server ? <Overview server={server} /> : null;
}

function Overview({ server }: { server: ServerSummary }) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const navigate = useNavigate();
  const { check } = useServers();
  const live = useLiveOp(server.id);
  const now = useNow();
  const [busy, setBusy] = useState<string | null>(null);
  const [notes, setNotes] = useState<string | null>(null);

  const status = server.status;
  const problems = status?.problems ?? [];
  const update = status?.update ?? null;
  const base = `/server/${encodeURIComponent(server.id)}`;

  // The notes of the new version come from the release information.
  useEffect(() => {
    if (!update) return;
    let alive = true;
    bridge.releaseInfo(server.id).then(
      (r) => alive && setNotes(r.latest?.notes.split('\n')[0]?.trim() || null),
      () => undefined,
    );
    return () => {
      alive = false;
    };
  }, [bridge, server.id, update]);

  // When an operation ends the status is read again, and then its events are forgotten.
  const phase = livePhase(live);
  const resetLive = useRef(live.reset);
  resetLive.current = live.reset;
  useEffect(() => {
    if (phase !== 'finished') return;
    void check(server.id).finally(() => resetLive.current());
  }, [phase, check, server.id]);

  async function recheck(id: string) {
    setBusy(id);
    try {
      await check(server.id);
    } finally {
      setBusy(null);
    }
  }

  async function act(problem: Problem) {
    if (!problem.action) return;
    const target = actionTarget(problem.action, server);
    if (target.kind === 'route') return void navigate(target.to);
    setBusy(problem.id);
    try {
      if (target.call === 'serverRestart') await bridge.serverRestart(server.id);
      else if (target.call === 'dockerStart') await bridge.dockerStart();
      await check(server.id);
    } catch {
      // The status stays as it was; the next check says what happened.
    } finally {
      setBusy(null);
    }
  }

  // A run begun before this page was opened has no events yet: the status already says it is working.
  const statusWorking = status?.headline.key === 'working';
  const running = (live.op !== null && phase === 'running') || (live.op === null && statusWorking);
  const rows = restRows(server, t, locale, now);
  const address = server.publicUrl ?? (status?.facts.address ? `http://${status.facts.address}` : null);
  const allGood = status !== null && problems.length === 0;

  const opTitle = (() => {
    if (!running) return '';
    const headline = status?.headline.key === 'working' ? status.headline.params : {};
    return headlineText(t, locale, { key: 'working', params: { ...headline, op: live.op ?? String(headline.op ?? 'update'), version: String(headline.version ?? update?.version ?? '') } }, now);
  })();

  return (
    <div className={styles.page}>
      <PageTitle
        title={t('admin.views.overview')}
        subtitle={subtitle(t, server)}
        actions={
          <Button variant="secondary" disabled={busy !== null} onClick={() => void recheck('recheck')}>
            <ServerGlyph name="refresh" size={16} />
            {t(busy === 'recheck' ? 'aserver.overview.rechecking' : 'aserver.overview.recheck')}
          </Button>
        }
      />

      {running ? (
        <Panel as="section" className={styles.running} aria-label={opTitle}>
          <h2 className={styles.runningTitle}>{opTitle}</h2>
          <StepList
            steps={live.steps.map((s) => ({
              id: s.step,
              label: t(`admin.steps.${s.step}`),
              state: s.state,
              fraction: s.fraction,
            }))}
          />
          <TechDetails lines={live.lines} />
        </Panel>
      ) : null}

      <div className={styles.columns}>
        <div className={styles.left}>
          {problems.length > 0 ? (
            <section className={styles.group}>
              <SectionTitle>{t('aserver.overview.fix')}</SectionTitle>
              <Panel className={styles.list}>
                {problems.map((problem, i) => {
                  const text = problemText(t, locale, problem, now);
                  const second = SECOND_BUTTON[problem.id];
                  return (
                    <article key={problem.id} className={styles.problem}>
                      <span className={styles.icon} data-tone="warn">
                        <RowGlyph name={PROBLEM_ICON[problem.id]} />
                      </span>
                      <div className={styles.body}>
                        <h3 className={styles.title}>{text.title}</h3>
                        <p className={styles.text}>{text.text}</p>
                        <div className={styles.buttons}>
                          {problem.action ? (
                            <Button size="sm" variant={i === 0 ? 'primary' : 'secondary'} disabled={busy !== null} onClick={() => void act(problem)}>
                              {t(`admin.actions.${problem.action}`)}
                            </Button>
                          ) : null}
                          {second ? (
                            <Button size="sm" variant="ghost" onClick={() => void navigate(`${base}/${second.area}`)}>
                              {second.label === 'check' ? t('aserver.overview.check') : t('admin.common.technicalDetails')}
                            </Button>
                          ) : null}
                        </div>
                      </div>
                    </article>
                  );
                })}
              </Panel>
            </section>
          ) : null}

          {update ? (
            <section className={styles.group}>
              <SectionTitle>{t('aserver.overview.news')}</SectionTitle>
              <Panel className={styles.news}>
                <span className={styles.icon} data-tone="ok">
                  <DownloadGlyph size={18} />
                </span>
                <div className={styles.body}>
                  <h3 className={styles.title}>{t('aserver.overview.newsTitle', { version: update.version })}</h3>
                  <p className={styles.text}>
                    {notes ? t('aserver.overview.newsText', { notes }) : t('aserver.overview.newsTextPlain')}
                  </p>
                </div>
                <Button
                  variant="secondary"
                  size="sm"
                  onClick={() => {
                    const target = actionTarget('update', server);
                    if (target.kind === 'route') void navigate(target.to);
                  }}
                >
                  {t('admin.actions.update')}
                </Button>
              </Panel>
            </section>
          ) : null}

          {server.journal.length > 0 ? (
            <section className={styles.group}>
              <SectionTitle>{t('aserver.overview.recent')}</SectionTitle>
              <Panel className={styles.list}>
                {server.journal.map((entry, i) => (
                  <div key={`${entry.at}-${i}`} className={styles.entry}>
                    <Tag tone={entry.kind === 'rolledBack' ? 'warn' : 'ok'}>
                      {t(entry.kind === 'rolledBack' ? 'aserver.overview.result.rolledBack' : 'aserver.overview.result.ok')}
                    </Tag>
                    <span className={styles.entryText}>{journalText(t, entry)}</span>
                    <span className={styles.when}>{journalWhen(t, locale, entry.at, now)}</span>
                  </div>
                ))}
              </Panel>
            </section>
          ) : null}
        </div>

        {rows.length > 0 || address ? (
          <section className={styles.right}>
            <SectionTitle>{t(allGood ? 'aserver.overview.restAll' : 'aserver.overview.rest')}</SectionTitle>
            <Panel className={styles.facts}>
              {rows.map((row) => (
                <div key={row.key} className={styles.fact}>
                  <span className={styles.factIcon}>
                    <RowGlyph name={row.icon} size={16} />
                  </span>
                  <span className={styles.factLabel}>{row.label}</span>
                  <span className={styles.factValue}>{row.value}</span>
                </div>
              ))}
              {address ? (
                <div className={styles.addressRow}>
                  <div className={styles.fact}>
                    <span className={styles.factIcon}>
                      <ServerGlyph name="globe" size={16} />
                    </span>
                    <span className={styles.factLabel}>{t('admin.facts.address')}</span>
                  </div>
                  <CopyField value={address} />
                </div>
              ) : null}
            </Panel>
          </section>
        ) : null}
      </div>
    </div>
  );
}
