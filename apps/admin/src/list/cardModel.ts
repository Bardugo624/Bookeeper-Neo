import type { Locale } from '@bookeeper/i18n';
import type { ActionId, InstallStep, LiveOp, OpKind, ServerSummary, StepId, Tone } from '../bridge';
import { formatSize, headlineText } from '../kit/text';
import type { Translate } from '../shell/i18n';
import { formatAgo, formatDate, formatDayTime } from './format';

/** The state of a status older than this is not to be trusted: the card says «Controllo…». */
export const STALE_MS = 15 * 60 * 1000;

/** The steps each operation goes through, to say «passo 4 di 5». */
const OP_STEPS: Record<OpKind, StepId[]> = {
  install: ['prepare', 'download', 'verify', 'load', 'start', 'health'],
  docker: ['dockerRepo', 'dockerPackages', 'dockerService'],
  update: ['download', 'verify', 'snapshot', 'switch', 'health'],
  rollback: ['stop', 'restore', 'restart'],
  restart: ['restart'],
  rotateKey: ['generate', 'addKey', 'testKey', 'removeKey'],
  caddy: ['restart'],
  domain: ['write', 'certificate'],
  uninstall: ['stop', 'remove', 'deleteData'],
  googleKey: ['testKey'],
};

export type LivePhase = 'idle' | 'running' | 'finished';

/** An operation that sends events is running until a step fails or its last step is done. */
export function livePhase(live: LiveOp): LivePhase {
  if (live.op === null) return 'idle';
  if (live.steps.length === 0) return 'running';
  if (live.steps.some((s) => s.state === 'failed')) return 'finished';
  const last = OP_STEPS[live.op].at(-1);
  return live.steps.some((s) => s.step === last && s.state === 'done') ? 'finished' : 'running';
}

export interface Fact {
  label: string;
  value: string;
}

export interface ButtonSpec {
  id: ActionId | 'news' | 'log' | 'follow' | 'abandon';
  label: string;
  variant: 'primary' | 'secondary' | 'ghost';
  icon?: 'power' | 'download';
}

export interface CardModel {
  tone: Tone;
  /** The sentence under the name. */
  phrase: string;
  warn: boolean;
  /** «Avvio il server nuovo · passo 4 di 5», while an operation runs. */
  stepLine: string | null;
  /** 0..1 while an operation runs. */
  fraction: number | null;
  facts: Fact[];
  /** The action of the first problem (or the update), and the quiet button beside it. */
  buttons: ButtonSpec[];
  /** «Controllato 2 minuti fa», when everything is in order. */
  checked: string | null;
  kind: 'checking' | 'working' | 'installHalf' | 'status';
}

interface Ctx {
  t: Translate;
  locale: Locale;
  now: number;
  live: LiveOp;
}

function installFacts({ t, locale, now }: Ctx, server: ServerSummary): Fact[] {
  const install = server.install;
  if (!install) return [];
  const known = ['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done'] as const satisfies readonly InstallStep[];
  const stepLabels: Record<InstallStep, string> = {
    where: t('alist.card.installSteps.where'),
    access: t('alist.card.installSteps.access'),
    checks: t('alist.card.installSteps.checks'),
    address: t('alist.card.installSteps.address'),
    install: t('alist.card.installSteps.install'),
    invite: t('alist.card.installSteps.invite'),
    sources: t('alist.card.installSteps.sources'),
    done: t('alist.card.installSteps.done'),
  };
  return [
    { label: t('alist.card.labels.lastStep'), value: known.includes(install.step) ? stepLabels[install.step] : install.step },
    { label: t('alist.card.labels.left'), value: formatDayTime(t, locale, install.updatedAt, now) },
  ];
}

function statusFacts({ t, locale, now }: Ctx, server: ServerSummary, changing: { from: string; to: string } | null): Fact[] {
  const status = server.status;
  if (!status) return [];
  const f = status.facts;
  const key = status.headline.key;

  if (key === 'vpsDown' || key === 'serverStopped') {
    const down = key === 'vpsDown';
    const facts: Fact[] = [
      { label: t('alist.card.labels.lastAnswer'), value: f.lastAnswer ? formatDayTime(t, locale, f.lastAnswer, now) : '—' },
    ];
    if (server.place === 'vps') {
      facts.push({
        label: t('alist.card.labels.ssh'),
        value: down
          ? t('alist.card.values.sshDown')
          : f.ssh === 'refused'
            ? t('alist.card.values.sshRefused')
            : t('alist.card.values.sshOk'),
      });
    }
    facts.push({
      label: t('alist.card.labels.server'),
      value: down ? t('alist.card.values.serverUnreachable') : t('alist.card.values.serverStopped'),
    });
    return facts;
  }

  const facts: Fact[] = [];
  const version = changing ? t('alist.card.versionChange', changing) : (f.version ?? '—');
  facts.push({ label: t('alist.card.labels.version'), value: version });
  if (f.address) {
    facts.push({ label: t('alist.card.labels.address'), value: f.address });
  } else if (f.httpsUntil) {
    const date = formatDate(locale, f.httpsUntil);
    facts.push({
      label: t('alist.card.labels.https'),
      value: key === 'certExpiring' ? t('alist.card.values.httpsExpiring', { date }) : t('alist.card.values.httpsUntil', { date }),
    });
  }
  if (changing) return facts;
  if (f.diskFreeBytes != null) {
    facts.push({
      label: t('alist.card.labels.disk'),
      value: t('alist.card.values.diskFree', { free: formatSize(locale, f.diskFreeBytes) }),
    });
  }
  const keys =
    f.google === 'active'
      ? t('alist.card.values.keysActive')
      : f.google === 'invalid'
        ? t('alist.card.values.keysInvalid')
        : f.google === 'quota'
          ? t('alist.card.values.keysQuota')
          : f.google === 'none'
            ? t('alist.card.values.keysNone')
            : null;
  if (keys) facts.push({ label: t('alist.card.labels.keys'), value: keys });
  return facts;
}

/** What a card says and offers, from the server, the live events and the clock. */
export function cardModel(server: ServerSummary, ctx: Ctx): CardModel {
  const { t, locale, now, live } = ctx;
  const status = server.status;
  const phase = livePhase(live);
  const running = live.op !== null && phase === 'running';
  const workingStatus = status?.tone === 'work' && live.op === null;

  if (running || workingStatus) {
    const headline = status?.headline.key === 'working' ? status.headline.params : {};
    const op = (running ? live.op : typeof headline.op === 'string' ? (headline.op as OpKind) : 'update') as OpKind;
    const toVersion = String(headline.version ?? status?.update?.version ?? status?.facts.version ?? '');
    const phrase = headlineText(t, locale, { key: 'working', params: { ...headline, op, version: toVersion } }, now);

    const list = OP_STEPS[op];
    const current = [...live.steps].reverse().find((s) => s.state === 'running') ?? live.steps.at(-1) ?? null;
    let stepLine: string | null = null;
    let fraction: number | null = null;
    if (current) {
      const at = list.indexOf(current.step);
      const n = at === -1 ? live.steps.length : at + 1;
      const total = Math.max(list.length, n);
      const step = t(`admin.steps.${current.step}`);
      stepLine = total > 1 ? t('alist.card.stepLine', { step, position: t('alist.card.stepOf', { n, total }) }) : step;
      fraction = Math.min(1, (n - 1 + (current.state === 'done' ? 1 : (current.fraction ?? 0))) / total);
    }
    const from = status?.facts.version;
    const changing = op === 'update' && from && toVersion ? { from, to: toVersion } : null;
    return {
      kind: 'working',
      tone: 'work',
      phrase,
      warn: false,
      stepLine,
      fraction: fraction ?? 0,
      facts: statusFacts(ctx, server, changing),
      buttons: [{ id: 'follow', label: t('alist.card.follow'), variant: 'ghost' }],
      checked: null,
    };
  }

  if (server.install) {
    return {
      kind: 'installHalf',
      tone: 'unknown',
      phrase: t('admin.status.installHalf'),
      warn: false,
      stepLine: null,
      fraction: null,
      facts: installFacts(ctx, server),
      buttons: [
        { id: 'resume', label: t('alist.card.resume'), variant: 'secondary' },
        { id: 'abandon', label: t('alist.card.abandon'), variant: 'ghost' },
      ],
      checked: null,
    };
  }

  const fresh = status != null && now - Date.parse(status.checkedAt) <= STALE_MS;
  if (!status || !fresh) {
    return {
      kind: 'checking',
      tone: 'unknown',
      phrase: t('alist.card.checking'),
      warn: false,
      stepLine: null,
      fraction: null,
      facts: [],
      buttons: [],
      checked: null,
    };
  }

  const key = status.headline.key;
  const action: ActionId | null = status.problems[0]?.action ?? (status.problems.length === 0 && status.update ? 'update' : null);
  const buttons: ButtonSpec[] = [];
  if (action) {
    const primary = action === 'update' || action === 'restartServer';
    buttons.push({
      id: action,
      label: action === 'update' && status.update ? t('alist.card.updateTo', { version: status.update.version }) : t(`admin.actions.${action}`),
      variant: primary ? 'primary' : 'secondary',
      ...(action === 'update' ? { icon: 'download' as const } : action === 'restartServer' ? { icon: 'power' as const } : {}),
    });
    if (action === 'update') buttons.push({ id: 'news', label: t('alist.card.news'), variant: 'ghost' });
    if (key === 'serverStopped') buttons.push({ id: 'log', label: t('alist.card.log'), variant: 'ghost' });
  }

  return {
    kind: 'status',
    tone: status.tone,
    phrase: headlineText(t, locale, status.headline, now),
    warn: status.tone === 'warn',
    stepLine: null,
    fraction: null,
    facts: statusFacts(ctx, server, null),
    buttons,
    checked: buttons.length === 0 ? t('alist.card.checked', { when: formatAgo(locale, status.checkedAt, now) }) : null,
  };
}
