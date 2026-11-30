import { useEffect, useRef, useState } from 'react';
import { Navigate, useLocation, useNavigate, useParams, useSearchParams } from 'react-router';
import { Button, Icon, Spinner } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import type { AdoptFound, Place, ServerId } from '../bridge/types';
import { Panel } from '../kit';
import { useT } from '../shell/i18n';
import { AccessStep } from './AccessStep';
import { Frame, Loading, Page, Verdict } from './parts';
import { errorText, useRecord, type Seed } from './record';
import { connectSteps, nextOf, previousOf, type ConnectStep } from './steps';
import { WhereStep } from './WhereStep';
import { NotFound, WizardLayout } from './WizardLayout';
import styles from './install.module.css';

/** `/connect` and `/connect/:id`: Dove, Accesso (on a VPS), «Ho trovato», Fatto. */
export function ConnectWizard() {
  const t = useT();
  return (
    <Page title={t('admin.views.connectWizard')}>
      <ConnectRoute />
    </Page>
  );
}

function ConnectRoute() {
  const { id } = useParams();
  const { state } = useLocation();
  const t = useT();
  const rec = useRecord(id);
  const seed = (state as { seed?: Seed } | null)?.seed ?? null;

  if (!rec.loaded) return <Loading label={t('ainstall.layout.loading')} />;
  if (id && !rec.server && !seed) return <NotFound />;
  if (rec.server && rec.server.install === null && !seed) return <Navigate to={`/server/${encodeURIComponent(id ?? '')}/overview`} replace />;
  // `/add` and `/add/:id` share this component: a new server starts a new wizard.
  return <Wizard key={id ?? '(new)'} id={id} seed={seed} rec={rec} />;
}

function startStep(place: Place, saved: string | null): ConnectStep {
  if (saved === null) return 'where';
  if (place === 'vps' && (saved === 'where' || saved === 'access')) return 'access';
  return 'found';
}

function Wizard({ id, seed, rec }: { id: ServerId | undefined; seed: Seed | null; rec: ReturnType<typeof useRecord> }) {
  const t = useT();
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const server = rec.server;
  const placeParam = params.get('place');
  const initialPlace: Place | null = placeParam === 'local' || placeParam === 'vps' ? placeParam : null;
  const [chosen, setChosen] = useState<Place>(initialPlace ?? 'local');
  const place: Place = server?.place ?? seed?.place ?? chosen;
  const order = connectSteps(place);
  const [step, setStep] = useState<ConnectStep>(() => {
    if (seed && order.includes(seed.step as ConnectStep)) return seed.step as ConnectStep;
    return id ? startStep(place, server?.install?.step ?? null) : 'where';
  });

  const advance = async () => {
    await rec.refresh();
    setStep((s) => nextOf(order, s));
  };
  const back = step === 'access' ? () => setStep((s) => previousOf(order, s) ?? s) : undefined;

  const vps = server?.vps ?? seed?.vps ?? null;
  const subtitle = place === 'vps' ? (vps?.host ? t('ainstall.layout.vpsAt', { host: vps.host }) : t('ainstall.layout.vps')) : t('ainstall.layout.local');
  const index = order.indexOf(step);
  const steps = order.map((s, i) => ({
    id: s,
    label: t(`ainstall.stepNames.${s}`),
    state: i === index ? ('current' as const) : i < index ? ('done' as const) : ('pending' as const),
  }));

  let panel;
  if (step === 'where' || !id) {
    panel = (
      <WhereStep
        mode="connect"
        server={server}
        id={id}
        servers={rec.servers}
        initialPlace={initialPlace}
        onPlace={setChosen}
        onBack={() => navigate('/')}
        onDone={(r) => {
          if (id) void advance();
          else
            navigate(`/connect/${encodeURIComponent(r.id)}`, {
              replace: true,
              state: { seed: { place: r.place, name: r.name, vps: r.vps, step: nextOf(connectSteps(r.place), 'where') } satisfies Seed },
            });
        }}
      />
    );
  } else if (step === 'access') {
    panel = <AccessStep id={id} server={server} onBack={back} onDone={() => void advance()} />;
  } else if (step === 'found') {
    // The connection closes the record: the page must not read it again and leave.
    panel = (
      <FoundStep
        id={id}
        place={place}
        name={server?.name ?? seed?.name ?? ''}
        vps={vps}
        onConnected={() => setStep((s) => nextOf(order, s))}
      />
    );
  } else {
    return <ConnectedStep id={id} name={server?.name ?? seed?.name ?? ''} />;
  }

  return (
    <WizardLayout title={t('ainstall.layout.connectTitle')} subtitle={subtitle} steps={steps}>
      {panel}
    </WizardLayout>
  );
}

interface FoundStepProps {
  id: ServerId;
  place: Place;
  name: string;
  vps: Seed['vps'];
  onConnected(): void;
}

/** «Ho trovato»: what the search found, told in one sentence with its facts; «Collega». Or: there is nothing here. */
function FoundStep({ id, place, name, vps, onConnected }: FoundStepProps) {
  const t = useT();
  const bridge = useBridge();
  const navigate = useNavigate();
  const [scan, setScan] = useState<{ state: 'scanning' } | { state: 'found'; found: AdoptFound } | { state: 'none' } | { state: 'error'; text: string }>({ state: 'scanning' });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const started = useRef(false);

  const search = () => {
    setScan({ state: 'scanning' });
    bridge.adoptScan(id).then(
      (found) => setScan(found ? { state: 'found', found } : { state: 'none' }),
      (e: unknown) => setScan({ state: 'error', text: errorText(t, e) }),
    );
  };
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    search();
    // Once, when the step opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const where = t(`ainstall.connect.where.${place}`);
  const confirm = async () => {
    setBusy(true);
    setError(null);
    try {
      await bridge.adoptConfirm(id);
      onConnected();
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
    }
  };

  if (scan.state === 'none') {
    return (
      <Frame
        title={t('ainstall.connect.none.title')}
        sentence={t('ainstall.connect.none.text', { where })}
        primary={
          <Button
            variant="primary"
            onClick={() =>
              navigate(`/add/${encodeURIComponent(id)}`, {
                state: { seed: { place, name, vps, step: 'checks' } satisfies Seed },
              })
            }
          >
            {t('ainstall.connect.none.install')}
          </Button>
        }
      />
    );
  }

  if (scan.state === 'found') {
    const f = scan.found;
    const proxy = t(`ainstall.connect.found.proxy.${f.proxy}`);
    const vars = { dir: f.dir, service: f.service, imageRef: f.imageRef, proxy, version: f.version ?? '' };
    const sentence = f.version ? t('ainstall.connect.found.withVersion', vars) : t('ainstall.connect.found.noVersion', vars);
    return (
      <Frame
        title={t('ainstall.stepNames.found')}
        sentence={sentence}
        primary={
          <Button variant="primary" loading={busy} loadingLabel={t('ainstall.connect.found.confirm')} onClick={() => void confirm()}>
            {t('ainstall.connect.found.confirm')}
          </Button>
        }
      >
        <Panel as="section" aria-label={t('ainstall.stepNames.found')}>
          <dl className={styles.facts}>
            <dt>{t('ainstall.connect.found.facts.dir')}</dt>
            <dd>{f.dir}</dd>
            <dt>{t('ainstall.connect.found.facts.service')}</dt>
            <dd>{f.service}</dd>
            <dt>{t('ainstall.connect.found.facts.image')}</dt>
            <dd>{f.imageRef}</dd>
            {f.version ? (
              <>
                <dt>{t('ainstall.connect.found.facts.version')}</dt>
                <dd>{f.version}</dd>
              </>
            ) : null}
            {f.publicUrl ? (
              <>
                <dt>{t('ainstall.connect.found.facts.address')}</dt>
                <dd>{f.publicUrl}</dd>
              </>
            ) : null}
            <dt>{t('ainstall.connect.found.facts.google')}</dt>
            <dd>{t(f.googleKeyFromEnv ? 'ainstall.connect.found.googleEnv' : 'ainstall.connect.found.googleNone')}</dd>
          </dl>
        </Panel>
        {error ? <Verdict tone="warn">{error}</Verdict> : null}
      </Frame>
    );
  }

  return (
    <Frame
      title={t('ainstall.connect.title.found')}
      sentence={t('ainstall.connect.sentence.found', { where })}
      primary={
        scan.state === 'error' ? (
          <Button variant="primary" onClick={search}>
            {t('admin.common.retry')}
          </Button>
        ) : undefined
      }
    >
      {scan.state === 'scanning' ? (
        <p className={styles.hint}>
          <Spinner label={t('ainstall.connect.scanning')} size={14} /> {t('ainstall.connect.scanning')}
        </p>
      ) : (
        <Verdict tone="warn">{scan.text}</Verdict>
      )}
    </Frame>
  );
}

/** «Fatto»: the server is connected; people and invitations need the account of the server. */
function ConnectedStep({ id, name }: { id: ServerId; name: string }) {
  const t = useT();
  const navigate = useNavigate();
  const to = (area: string) => navigate(`/server/${encodeURIComponent(id)}/${area}`);
  return (
    <section className={styles.finish} aria-labelledby="install-title">
      <div className={styles.finishInner}>
        <span className={styles.finishMark} aria-hidden="true">
          <Icon name="check" size={24} />
        </span>
        <h2 id="install-title" className={styles.finishTitle}>
          {t('ainstall.connect.title.done')}
        </h2>
        <p className={styles.finishSentence}>
          {name} · {t('ainstall.connect.sentence.done')}
        </p>
        <div className={styles.note}>
          <span className={styles.noteIcon}>
            <Icon name="users" size={16} />
          </span>
          <span className={styles.noteText}>{t('ainstall.connect.done.people')}</span>
          <button type="button" className={styles.linkButton} onClick={() => to('people')}>
            {t('ainstall.connect.done.peopleAction')}
          </button>
        </div>
        <div className={styles.finishActions}>
          <Button variant="primary" onClick={() => to('overview')}>
            {t('ainstall.connect.done.go')}
          </Button>
          <Button variant="ghost" onClick={() => navigate('/')}>
            {t('ainstall.done.all')}
          </Button>
        </div>
      </div>
    </section>
  );
}
