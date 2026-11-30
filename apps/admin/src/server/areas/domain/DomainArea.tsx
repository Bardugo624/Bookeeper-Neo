import { useCallback, useEffect, useState } from 'react';
import { useParams } from 'react-router';
import { Button, Field, Input } from '@bookeeper/ui/base';
import { Dialog } from '@bookeeper/ui/overlays';
import {
  asAdminError,
  useBridge,
  useLiveOp,
  useServers,
  type DomainCheck,
  type OpOutcome,
  type ServerId,
  type StepId,
  type TechLine,
  type TlsInfo,
} from '../../../bridge';
import { PageTitle, Panel, StepList, TechDetails, type StepItem } from '../../../kit';
import { useLocale, useT, type Translate } from '../../../shell/i18n';
import styles from './DomainArea.module.css';

/** The port the Bookeeper server listens on; the example lines of a web server point to it. */
const SERVER_PORT = 7842;

const RETRY_STEPS: StepId[] = ['restart', 'certificate'];
const CHANGE_STEPS: StepId[] = ['write', 'restart', 'certificate'];

function useTls(id: ServerId) {
  const bridge = useBridge();
  const [tls, setTls] = useState<TlsInfo | null>(null);
  const [failed, setFailed] = useState(false);
  const reload = useCallback(async () => {
    try {
      setTls(await bridge.tlsInfo(id));
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }, [bridge, id]);
  useEffect(() => {
    void reload();
  }, [reload]);
  return { tls, failed, reload };
}

/** The steps of `ids`, with the state the live events of the operation say. */
function stepItems(t: Translate, ids: StepId[], live: ReturnType<typeof useLiveOp>, op: 'caddy' | 'domain', outcome: OpOutcome | null): StepItem[] {
  const mine = live.op === op ? live.steps : [];
  return ids.map((step) => {
    const event = mine.find((e) => e.step === step);
    let state: StepItem['state'] = event ? event.state : 'pending';
    if (!event && outcome?.ok === false && outcome.step === step) state = 'failed';
    return { id: step, label: t(`admin.steps.${step}`), state, fraction: event?.fraction ?? null };
  });
}

/** What a failed operation says, in a sentence. */
function failureText(t: Translate, outcome: Extract<OpOutcome, { ok: false }>): string {
  return t(`admin.errors.${outcome.error}`);
}

/** «Dominio e HTTPS»: it reads `tlsInfo`, and shows what whoever manages the certificate lets Admin do. */
export function DomainArea() {
  const t = useT();
  const { id = '' } = useParams();
  const { tls, failed, reload } = useTls(id);
  const publicUrl = useServers().servers.find((s) => s.id === id)?.publicUrl ?? null;
  const managedBy = tls?.managedBy;

  return (
    <div className={styles.page}>
      <PageTitle title={t('akeys.domain.title')} subtitle={managedBy ? t(`akeys.domain.subtitle.${managedBy}`) : undefined} />
      <div className={styles.stack}>
        {failed && !tls ? (
          <p role="alert" className={styles.error}>
            {t('akeys.domain.loadError')}
          </p>
        ) : null}
        {tls?.managedBy === 'admin' ? <AdminCaddy id={id} tls={tls} reload={reload} /> : null}
        {tls?.managedBy === 'external' ? <External id={id} tls={tls} publicUrl={publicUrl} /> : null}
        {tls?.managedBy === 'server' ? <Home tls={tls} /> : null}
      </div>
    </div>
  );
}

function useDate() {
  const locale = useLocale();
  return (iso: string) => {
    const ms = Date.parse(iso);
    return Number.isNaN(ms) ? '—' : new Intl.DateTimeFormat(locale, { day: 'numeric', month: 'long', year: 'numeric' }).format(ms);
  };
}

function Certificate({ tls, date }: { tls: TlsInfo; date: (iso: string) => string }) {
  const t = useT();
  if (tls.kind === 'none') return <p className={styles.lead}>{t('akeys.domain.certificate.none')}</p>;
  return (
    <dl className={styles.facts}>
      <dt>{t('akeys.domain.certificate.title')}</dt>
      <dd>
        {[
          tls.issuer ? t('akeys.domain.certificate.issuer', { issuer: tls.issuer }) : null,
          tls.notAfter ? t('akeys.domain.certificate.until', { date: date(tls.notAfter) }) : null,
        ]
          .filter(Boolean)
          .join(' · ')}
      </dd>
      {tls.fingerprint ? (
        <>
          <dt>{t('akeys.domain.certificate.fingerprint')}</dt>
          <dd className={styles.mono}>{tls.fingerprint}</dd>
        </>
      ) : null}
    </dl>
  );
}

function AdminCaddy({ id, tls, reload }: { id: ServerId; tls: TlsInfo; reload: () => Promise<void> }) {
  const t = useT();
  const bridge = useBridge();
  const live = useLiveOp(id);
  const date = useDate();
  const [retrying, setRetrying] = useState(false);
  const [outcome, setOutcome] = useState<OpOutcome | null>(null);
  const [changing, setChanging] = useState(false);

  const retry = async () => {
    setRetrying(true);
    setOutcome(null);
    try {
      setOutcome(await bridge.caddyRestart(id));
    } catch (e) {
      setOutcome({ ok: false, error: asAdminError(e).code, step: null, rolledBack: false, detail: null });
    }
    setRetrying(false);
    await reload();
  };

  const failed = outcome && !outcome.ok ? outcome : null;
  const showSteps = retrying || failed !== null;
  const lines: TechLine[] = live.op === 'caddy' ? live.lines : [];

  return (
    <>
      <Panel as="section" className={styles.card}>
        <dl className={styles.facts}>
          <dt>{t('akeys.domain.domain')}</dt>
          <dd className={styles.strong}>{tls.domain ?? t('akeys.domain.none')}</dd>
        </dl>
        <Certificate tls={tls} date={date} />
        <dl className={`${styles.facts} ${styles.gap}`}>
          <dt>{t('akeys.domain.certificate.email')}</dt>
          <dd>{tls.email ?? t('akeys.domain.certificate.noEmail')}</dd>
        </dl>
        <div className={`${styles.actions} ${styles.gapLg}`}>
          <Button onClick={() => setChanging(true)} disabled={retrying}>
            {t('akeys.domain.change.open')}
          </Button>
        </div>
      </Panel>

      {tls.lastRenewalError || showSteps ? (
        <section className={styles.amber} aria-label={t('akeys.domain.renewal.title')}>
          {tls.lastRenewalError ? (
            <>
              <p className={styles.amberTitle}>{t('akeys.domain.renewal.title')}</p>
              <p className={styles.amberText}>{tls.lastRenewalError}</p>
            </>
          ) : null}
          <div className={styles.actions}>
            <Button variant="primary" onClick={() => void retry()} loading={retrying} loadingLabel={t('akeys.domain.renewal.retrying')}>
              {t('akeys.domain.renewal.retry')}
            </Button>
          </div>
          {showSteps ? (
            <div className={styles.steps}>
              <StepList steps={stepItems(t, RETRY_STEPS, live, 'caddy', outcome)} />
              {failed ? (
                <p role="alert" className={styles.error}>
                  {failureText(t, failed)}
                </p>
              ) : null}
              {lines.length > 0 || failed ? <TechDetails lines={lines} /> : null}
            </div>
          ) : null}
        </section>
      ) : null}

      <ChangeDomain id={id} open={changing} onOpenChange={setChanging} currentEmail={tls.email} onDone={reload} />
    </>
  );
}

function ChangeDomain({
  id,
  open,
  onOpenChange,
  currentEmail,
  onDone,
}: {
  id: ServerId;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  currentEmail: string | null;
  onDone: () => Promise<void>;
}) {
  const t = useT();
  const bridge = useBridge();
  const live = useLiveOp(id);
  const [domain, setDomain] = useState('');
  const [email, setEmail] = useState(currentEmail ?? '');
  const [checking, setChecking] = useState(false);
  const [dns, setDns] = useState<DomainCheck | null>(null);
  const [dnsError, setDnsError] = useState<string | null>(null);
  const [working, setWorking] = useState(false);
  const [outcome, setOutcome] = useState<OpOutcome | null>(null);

  // Whatever the field says now, the last check is no longer about it.
  const edit = (value: string) => {
    setDomain(value);
    setDns(null);
    setDnsError(null);
  };

  const close = (next: boolean) => {
    if (working) return;
    if (!next) {
      setDns(null);
      setDnsError(null);
      setOutcome(null);
      live.reset();
    }
    onOpenChange(next);
  };

  const check = async () => {
    const value = domain.trim();
    if (!value) return;
    setChecking(true);
    setDns(null);
    setDnsError(null);
    try {
      setDns(await bridge.checkDomain(id, value));
    } catch (e) {
      setDnsError(t(`admin.errors.${asAdminError(e).code}`));
    }
    setChecking(false);
  };

  const change = async () => {
    setWorking(true);
    setOutcome(null);
    let result: OpOutcome;
    try {
      result = await bridge.domainChange(id, domain.trim(), email.trim() || null);
    } catch (e) {
      result = { ok: false, error: asAdminError(e).code, step: null, rolledBack: false, detail: null };
    }
    setWorking(false);
    setOutcome(result);
    if (result.ok) {
      await onDone();
      setDns(null);
      setDomain('');
      live.reset();
      onOpenChange(false);
    }
  };

  const failed = outcome && !outcome.ok ? outcome : null;
  const addresses = dns?.addresses.join(', ') ?? '';

  return (
    <Dialog
      open={open}
      onOpenChange={close}
      title={t('akeys.domain.change.title')}
      description={t('akeys.domain.change.text')}
      closeLabel={t('admin.common.close')}
      footer={
        <>
          <Button variant="ghost" onClick={() => close(false)} disabled={working}>
            {t('admin.common.cancel')}
          </Button>
          <Button
            variant="primary"
            onClick={() => void change()}
            disabled={!dns?.pointsHere || working}
            loading={working}
            loadingLabel={t('akeys.domain.change.working')}
          >
            {t('akeys.domain.change.confirm')}
          </Button>
        </>
      }
    >
      <div className={styles.dialogBody}>
        <div className={styles.checkRow}>
          <div className={styles.grow}>
            <Field label={t('akeys.domain.change.domain')}>
              <Input
                value={domain}
                placeholder={t('akeys.domain.change.domainPlaceholder')}
                autoComplete="off"
                spellCheck={false}
                disabled={working}
                onChange={(e) => edit(e.target.value)}
              />
            </Field>
          </div>
          <Button onClick={() => void check()} disabled={domain.trim() === '' || working} loading={checking} loadingLabel={t('akeys.domain.change.checking')}>
            {t('akeys.domain.change.check')}
          </Button>
        </div>
        {dns ? (
          dns.pointsHere ? (
            <p className={styles.dnsOk} role="status">
              {t('akeys.domain.change.points', { domain: dns.domain, addresses })}
            </p>
          ) : (
            <p className={styles.dnsBad} role="status">
              {dns.addresses.length === 0
                ? t('akeys.domain.change.pointsNowhere', { domain: dns.domain })
                : t('akeys.domain.change.pointsElsewhere', { domain: dns.domain, addresses })}
            </p>
          )
        ) : null}
        {dnsError ? (
          <p role="alert" className={styles.dnsBad}>
            {dnsError}
          </p>
        ) : null}
        <Field label={t('akeys.domain.change.email')}>
          <Input type="email" value={email} autoComplete="off" disabled={working} onChange={(e) => setEmail(e.target.value)} />
        </Field>
        {working || failed ? (
          <div>
            <StepList steps={stepItems(t, CHANGE_STEPS, live, 'domain', outcome)} />
            {failed ? (
              <p role="alert" className={styles.dnsBad}>
                {failureText(t, failed)}
              </p>
            ) : null}
            {failed ? <TechDetails lines={live.op === 'domain' ? live.lines : []} /> : null}
          </div>
        ) : null}
      </div>
    </Dialog>
  );
}

function External({ id, tls, publicUrl }: { id: ServerId; tls: TlsInfo; publicUrl: string | null }) {
  const t = useT();
  const date = useDate();
  const host = tls.domain ?? (publicUrl ? publicUrl.replace(/^https?:\/\//, '').replace(/\/.*$/, '') : 'libri.example.com');
  const line = (op: TechLine['op'], text: string): TechLine => ({ serverId: id, op, kind: 'out', text });
  const examples: TechLine[] = [
    line('caddy', `# ${t('akeys.domain.external.caddyLabel')}`),
    line('caddy', `${host} {`),
    line('caddy', `  reverse_proxy 127.0.0.1:${SERVER_PORT}`),
    line('caddy', '}'),
    line('caddy', ''),
    line('caddy', `# ${t('akeys.domain.external.nginxLabel')}`),
    line('caddy', 'location / {'),
    line('caddy', `  proxy_pass http://127.0.0.1:${SERVER_PORT};`),
    line('caddy', '  proxy_set_header Host $host;'),
    line('caddy', '  proxy_set_header X-Forwarded-Proto $scheme;'),
    line('caddy', '}'),
  ];
  return (
    <>
      <Panel as="section" className={styles.card}>
        <h2 className={styles.banner}>{t('akeys.domain.external.banner')}</h2>
        <p className={styles.lead}>{t('akeys.domain.external.text')}</p>
        <dl className={`${styles.facts} ${styles.gapLg}`}>
          <dt>{t('akeys.domain.external.address')}</dt>
          <dd className={styles.strong}>{publicUrl ?? tls.domain ?? t('akeys.domain.none')}</dd>
        </dl>
        <p className={`${styles.label} ${styles.gapLg}`}>
          {t('akeys.domain.external.seen')}
        </p>
        <div className={styles.gap}>
          <Certificate tls={tls} date={date} />
        </div>
      </Panel>
      <div className={styles.examples}>
        <p className={styles.label}>{t('akeys.domain.external.examples')}</p>
        <TechDetails lines={examples} />
      </div>
    </>
  );
}

function Home({ tls }: { tls: TlsInfo }) {
  const t = useT();
  return (
    <Panel as="section" className={styles.card}>
      <h2 className={styles.label}>{t('akeys.domain.home.phrase')}</h2>
      {tls.phrase ? <p className={styles.phrase}>{tls.phrase}</p> : null}
      <p className={styles.note}>{t('akeys.domain.home.note')}</p>
      {tls.fingerprint ? (
        <dl className={`${styles.facts} ${styles.gapLg}`}>
          <dt>{t('akeys.domain.home.fingerprint')}</dt>
          <dd className={styles.mono}>{tls.fingerprint}</dd>
        </dl>
      ) : null}
    </Panel>
  );
}
