import { useState } from 'react';
import { Navigate, useLocation, useNavigate, useParams, useSearchParams } from 'react-router';
import { useBridge } from '../bridge';
import type { AddressChoice, ApiAccount, InstallStep, Place, ServerId } from '../bridge/types';
import { useT } from '../shell/i18n';
import { AccessStep } from './AccessStep';
import { AddressStep } from './AddressStep';
import { readAddressDraft, writeAddressDraft } from './addressDraft';
import { ChecksStep, type AddressDraft } from './ChecksStep';
import { DoneStep } from './DoneStep';
import { InviteStep } from './InviteStep';
import { Loading, Page } from './parts';
import { useRecord, type Seed } from './record';
import { RunStep } from './RunStep';
import { SourcesStep } from './SourcesStep';
import { canGoBack, installSteps, nextOf, previousOf, resumeStep } from './steps';
import { WhereStep } from './WhereStep';
import { NotFound, WizardLayout } from './WizardLayout';

/** `/add` (new; `?place=local|vps` already picks the way) and `/add/:id` (resuming). */
export function InstallWizard() {
  const t = useT();
  return (
    <Page title={t('admin.views.installWizard')}>
      <InstallRoute />
    </Page>
  );
}

function InstallRoute() {
  const { id } = useParams();
  const { state } = useLocation();
  const t = useT();
  const rec = useRecord(id);
  const seed = (state as { seed?: Seed } | null)?.seed ?? null;

  if (!rec.loaded) return <Loading label={t('ainstall.layout.loading')} />;
  if (id && !rec.server && !seed) return <NotFound />;
  // A server whose installation is over has nothing to resume.
  if (rec.server && rec.server.install === null && !seed) return <Navigate to={`/server/${encodeURIComponent(id ?? '')}/overview`} replace />;
  // `/add` and `/add/:id` share this component: a new server starts a new wizard.
  return <Wizard key={id ?? '(new)'} id={id} seed={seed} rec={rec} />;
}

function Wizard({ id, seed, rec }: { id: ServerId | undefined; seed: Seed | null; rec: ReturnType<typeof useRecord> }) {
  const t = useT();
  const bridge = useBridge();
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const server = rec.server;
  const placeParam = params.get('place');
  const initialPlace: Place | null = placeParam === 'local' || placeParam === 'vps' ? placeParam : null;
  const [chosen, setChosen] = useState<Place>(initialPlace ?? 'local');
  const place: Place = server?.place ?? seed?.place ?? chosen;
  const order = installSteps(place);

  const [step, setStep] = useState<InstallStep>(() => {
    if (seed && order.includes(seed.step as InstallStep)) return seed.step as InstallStep;
    return id ? resumeStep(place, server?.install?.step ?? null) : 'where';
  });
  const [draft, setDraft] = useState<AddressDraft>(() => readAddressDraft(id));
  const [address, setAddress] = useState<AddressChoice | null>(null);
  const [account, setAccount] = useState<ApiAccount | null>(null);

  const advance = async () => {
    await rec.refresh();
    setStep((s) => nextOf(order, s));
  };
  const back = canGoBack(step) ? () => setStep((s) => previousOf(order, s) ?? s) : undefined;

  const vps = server?.vps ?? seed?.vps ?? null;
  const subtitle = place === 'vps' ? (vps?.host ? t('ainstall.layout.vpsAt', { host: vps.host }) : t('ainstall.layout.vps')) : t('ainstall.layout.local');
  const done = new Set(server?.install?.done ?? []);
  const index = order.indexOf(step);
  const steps = order.map((s, i) => ({
    id: s,
    label: t(`ainstall.stepNames.${s}`),
    state: i === index ? ('current' as const) : i < index || done.has(s) ? ('done' as const) : ('pending' as const),
  }));

  if (step === 'done' && id) {
    return (
      <DoneStep
        id={id}
        server={server}
        account={account}
        onLeave={async (to) => {
          await bridge.installFinish(id);
          navigate(to === 'server' ? `/server/${encodeURIComponent(id)}/overview` : '/');
        }}
      />
    );
  }

  let panel;
  if (step === 'where' || !id) {
    panel = (
      <WhereStep
        mode="install"
        server={server}
        id={id}
        servers={rec.servers}
        initialPlace={initialPlace}
        onPlace={setChosen}
        onBack={() => navigate('/')}
        onDone={(r) => {
          if (id) void advance();
          else
            navigate(`/add/${encodeURIComponent(r.id)}`, {
              replace: true,
              state: { seed: { place: r.place, name: r.name, vps: r.vps, step: nextOf(installSteps(r.place), 'where') } satisfies Seed },
            });
        }}
      />
    );
  } else if (step === 'access') {
    panel = <AccessStep id={id} server={server} onBack={back} onDone={() => void advance()} />;
  } else if (step === 'checks') {
    panel = (
      <ChecksStep
        id={id}
        place={place}
        onBack={back}
        onNext={(d) => {
          setDraft(d ?? {});
          writeAddressDraft(id, d ?? {});
          void advance();
        }}
        onAdopt={() =>
          navigate(`/connect/${encodeURIComponent(id)}`, {
            state: { seed: { place, name: server?.name ?? seed?.name ?? '', vps, step: 'found' } satisfies Seed },
          })
        }
      />
    );
  } else if (step === 'address') {
    panel = (
      <AddressStep
        id={id}
        place={place}
        server={server}
        draft={draft}
        onBack={back}
        onDone={(choice) => {
          setAddress(choice);
          setDraft({});
          writeAddressDraft(id, {});
          void advance();
        }}
      />
    );
  } else if (step === 'install') {
    panel = <RunStep id={id} place={place} address={address ?? server?.address ?? null} onDone={() => void advance()} />;
  } else if (step === 'invite') {
    panel = <InviteStep id={id} account={account} onCreated={setAccount} onDone={() => void advance()} />;
  } else {
    panel = <SourcesStep id={id} onDone={() => void advance()} />;
  }

  return (
    <WizardLayout title={t('ainstall.layout.title')} subtitle={subtitle} steps={steps}>
      {panel}
    </WizardLayout>
  );
}
