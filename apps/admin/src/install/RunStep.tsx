import { useEffect, useRef, useState } from 'react';
import { Button } from '@bookeeper/ui/base';
import { useBridge, useLiveOp } from '../bridge';
import type { AddressChoice, OpOutcome, Place, ServerId, StepId } from '../bridge/types';
import { Panel, StepList, TechDetails } from '../kit';
import { useT } from '../shell/i18n';
import { failedStep, liveItems } from './liveSteps';
import { Frame, Verdict, useOpenOnMount } from './parts';
import { asAdminError } from '../bridge/errors';
import styles from './install.module.css';

export interface RunStepProps {
  id: ServerId;
  place: Place;
  /** The address chosen: with a domain Caddy waits for its certificate. */
  address: AddressChoice | null;
  onDone(): void;
}

const MB = 1e6;

/** «Installazione»: starts by itself; every step is a sentence, the running one has its bar; a failure offers «Riprova». */
export function RunStep({ id, place, address, onDone }: RunStepProps) {
  const t = useT();
  const bridge = useBridge();
  const live = useLiveOp(id);
  const [version, setVersion] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<OpOutcome | null>(null);
  const [running, setRunning] = useState(false);
  const started = useRef(false);
  const alive = useRef(true);
  const doneBefore = useRef(new Set<StepId>());

  const domain = address?.kind === 'caddy' ? address.domain : null;
  const ids: StepId[] = ['prepare', 'download', 'verify', 'load', 'start', ...(domain ? (['certificate'] as StepId[]) : []), 'health'];

  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  useEffect(() => {
    let current = true;
    bridge.releaseInfo(id).then(
      (info) => current && setVersion(info.latest?.version ?? info.current),
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [bridge, id]);

  const run = async () => {
    setRunning(true);
    setOutcome(null);
    try {
      const result = await bridge.installRun(id);
      if (alive.current) setOutcome(result);
    } catch (e) {
      const error = asAdminError(e);
      if (alive.current) setOutcome({ ok: false, error: error.code, step: null, rolledBack: false, detail: error.detail });
    } finally {
      if (alive.current) setRunning(false);
    }
  };

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void run();
    // Once, when the step opens.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  for (const e of live.steps) if (e.state === 'done') doneBefore.current.add(e.step);
  const ok = outcome?.ok === true;
  const failed = outcome && !outcome.ok ? outcome : null;
  const items = liveItems(ids, live.steps, failedStep(outcome), ok ? new Set(ids) : doneBefore.current, (step, event) => {
    switch (step) {
      case 'prepare':
        // Only a VPS has a known folder; on this computer it lives in the app's data folder, which the app doesn't report.
        return place === 'vps' ? { label: t('ainstall.run.steps.prepare'), detail: t('ainstall.run.dir.vps') } : { label: t('ainstall.run.steps.prepare') };
      case 'download': {
        const label = version ? t('ainstall.run.steps.download', { version }) : t('ainstall.run.steps.downloadNoVersion');
        return event?.bytes && event.state === 'running'
          ? { label, detail: t('ainstall.run.megabytes', { done: Math.round(event.bytes.done / MB), total: Math.round(event.bytes.total / MB) }) }
          : { label };
      }
      case 'start':
        return { label: t(domain ? 'ainstall.run.steps.startCaddy' : 'ainstall.run.steps.start') };
      case 'certificate':
        return { label: t('ainstall.run.steps.certificate', { domain: domain ?? '' }) };
      default:
        return { label: t(`ainstall.run.steps.${step}`) };
    }
  });
  const detailsRef = useOpenOnMount(true);

  return (
    <Frame
      title={t(`ainstall.run.title.${place}`)}
      sentence={t('ainstall.run.sentence')}
      size="xl"
      primary={
        ok ? (
          <Button variant="primary" onClick={onDone}>
            {t('admin.common.continue')}
          </Button>
        ) : undefined
      }
    >
      <Panel as="section" aria-label={t(`ainstall.run.title.${place}`)}>
        <StepList steps={items} />
      </Panel>
      {ok ? <Verdict tone="ok">{t('ainstall.run.finished')}</Verdict> : null}
      {failed ? (
        <>
          <Verdict tone="warn">{t(`admin.errors.${failed.error}`)}</Verdict>
          {failed.error === 'certificate_timeout' ? <p className={styles.hint}>{t('ainstall.run.certificateHint')}</p> : null}
          <div className={styles.actions}>
            <Button variant="primary" loading={running} loadingLabel={t('ainstall.run.retry')} onClick={() => void run()}>
              {t('ainstall.run.retry')}
            </Button>
          </div>
        </>
      ) : null}
      <div ref={detailsRef}>
        <TechDetails lines={live.lines} />
      </div>
    </Frame>
  );
}
