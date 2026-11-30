import { useCallback, useEffect, useRef, useState } from 'react';
import { Button, Icon } from '@bookeeper/ui/base';
import { Panel, StepList, TechDetails, formatSize } from '../kit';
import { asAdminError, useAppInfo, useBridge, useLiveOp } from '../bridge';
import type { CheckItem, Checks, OpOutcome, Place, ServerId, StepId, TechLine } from '../bridge/types';
import { useLocale, useT, type Translate } from '../shell/i18n';
import type { Locale } from '@bookeeper/i18n';
import { failedStep, liveItems } from './liveSteps';
import { Frame, ProblemBox, Verdict } from './parts';
import { errorText } from './record';
import styles from './install.module.css';

export const DOCKER_DESKTOP_URL = 'https://www.docker.com/products/docker-desktop/';
export const DOCKER_ENGINE_URL = 'https://docs.docker.com/engine/install/';
const NONE: ReadonlySet<StepId> = new Set();
const DOCKER_STEPS: StepId[] = ['dockerRepo', 'dockerPackages', 'dockerService'];

/** What the page carries from the checks to the address: a port to use instead, or the choice of an existing web server. */
export interface AddressDraft {
  port?: number;
  external?: boolean;
}

export interface ChecksStepProps {
  id: ServerId;
  /** Where the server is: known before the checks come back. */
  place?: Place;
  onBack?: () => void;
  onNext(draft?: AddressDraft): void;
  onAdopt(): void;
}

function valueText(t: Translate, locale: Locale, item: CheckItem, checks: Checks): string {
  const p = item.params;
  if (item.id === 'system' && item.state === 'ok') {
    const os = checks.os ?? (typeof p.os === 'string' ? p.os : '');
    const arch = checks.arch === 'arm64' ? 'arm64' : '64 bit';
    return os ? t('ainstall.checks.value.systemAndArch', { os, arch }) : arch;
  }
  if (item.id === 'arch' && item.state === 'ok') return checks.arch === 'arm64' ? 'arm64' : 'amd64';
  if (item.id === 'disk' && item.state !== 'unknown' && typeof p.free === 'number') {
    return t('ainstall.checks.value.diskFree', { free: formatSize(locale, p.free) });
  }
  if ((item.id === 'port' || item.id === 'ports') && item.state === 'problem' && typeof p.busyBy === 'string' && p.busyBy) {
    return t('ainstall.checks.value.busyBy', { busyBy: p.busyBy });
  }
  return t(`ainstall.checks.value.${item.id}.${item.state}`);
}

/** «Controlli»: the rows, the amber box of the problem that matters most with what can be done, and «Ricontrolla». */
export function ChecksStep({ id, place: placeProp, onBack, onNext, onAdopt }: ChecksStepProps) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const platform = useAppInfo()?.platform;
  const live = useLiveOp(id);
  const [checks, setChecks] = useState<Checks | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<OpOutcome | null>(null);
  const [installing, setInstalling] = useState(false);
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);

  const load = useCallback(async () => {
    setError(null);
    try {
      const result = await bridge.installChecks(id);
      if (alive.current) setChecks(result);
    } catch (e) {
      if (alive.current) setError(errorText(t, e));
    }
  }, [bridge, id, t]);

  useEffect(() => {
    void load();
  }, [load]);

  const installDocker = async () => {
    setInstalling(true);
    setOutcome(null);
    live.reset();
    try {
      const result = await bridge.installDocker(id);
      if (!alive.current) return;
      setOutcome(result);
      if (result.ok) await load();
    } catch (e) {
      if (alive.current) setOutcome({ ok: false, error: asAdminError(e).code, step: null, rolledBack: false, detail: null });
    } finally {
      if (alive.current) setInstalling(false);
    }
  };

  const problems = checks?.items.filter((i) => i.state === 'problem') ?? [];
  // A Bookeeper already there decides the way: it gets connected, not installed again.
  const main = problems.find((i) => i.fix === 'adopt') ?? problems.find((i) => i.fix !== null) ?? null;
  const blocking = problems.length > 0;
  const place = checks?.place ?? placeProp ?? 'local';

  const synthetic = (text: string): TechLine[] => [{ serverId: id, op: 'docker', kind: 'out', text }];

  let box = null;
  if (main?.fix === 'downloadDocker') {
    box = (
      <>
        <ProblemBox title={t('ainstall.checks.fix.downloadDocker.title')} text={t('ainstall.checks.fix.downloadDocker.text')}>
          <Button
            variant="primary"
            icon="link"
            onClick={() => void bridge.openExternal(platform === 'linux' ? DOCKER_ENGINE_URL : DOCKER_DESKTOP_URL)}
          >
            {t('ainstall.checks.fix.downloadDocker.download')}
          </Button>
          <Button onClick={() => void load()}>{t('ainstall.checks.fix.downloadDocker.recheck')}</Button>
        </ProblemBox>
        <TechDetails lines={synthetic(t('ainstall.checks.fix.downloadDocker.detail'))} />
      </>
    );
  } else if (main?.fix === 'installDocker') {
    const failed = outcome && !outcome.ok ? outcome : null;
    box = (
      <>
        <ProblemBox title={t('ainstall.checks.fix.installDocker.title')} text={t('ainstall.checks.fix.installDocker.text')}>
          <Button variant="primary" loading={installing} loadingLabel={t('ainstall.checks.fix.installDocker.running')} onClick={() => void installDocker()}>
            {t('ainstall.checks.fix.installDocker.action')}
          </Button>
        </ProblemBox>
        {installing || outcome ? (
          <>
            <StepList
              steps={liveItems(DOCKER_STEPS, live.steps, failedStep(outcome), NONE, (step) => ({ label: t(`admin.steps.${step}`) }))}
            />
            {failed ? <Verdict tone="warn">{t(`admin.errors.${failed.error}`)}</Verdict> : null}
          </>
        ) : null}
        <TechDetails lines={live.lines} />
      </>
    );
  } else if (main?.fix === 'useExternal') {
    box = (
      <ProblemBox title={t('ainstall.checks.fix.useExternal.title')} text={t('ainstall.checks.fix.useExternal.text')}>
        <Button variant="primary" onClick={() => onNext({ external: true })}>
          {t('ainstall.checks.fix.useExternal.action')}
        </Button>
      </ProblemBox>
    );
  } else if (main?.fix === 'changePort') {
    const suggested = Number(main.params.suggested);
    const vars = { port: String(main.params.port ?? 7842), suggested: Number.isFinite(suggested) ? suggested : 7843 };
    box = (
      <ProblemBox title={t('ainstall.checks.fix.changePort.title', vars)} text={t('ainstall.checks.fix.changePort.text', vars)}>
        <Button variant="primary" onClick={() => onNext({ port: vars.suggested })}>
          {t('ainstall.checks.fix.changePort.action', vars)}
        </Button>
      </ProblemBox>
    );
  } else if (main?.fix === 'adopt') {
    box = (
      <ProblemBox title={t('ainstall.checks.fix.adopt.title')} text={t('ainstall.checks.fix.adopt.text')}>
        <Button variant="primary" onClick={onAdopt}>
          {t('ainstall.checks.fix.adopt.action')}
        </Button>
      </ProblemBox>
    );
  } else if (blocking) {
    box = <ProblemBox title={t('ainstall.checks.fix.manual.title')} text={t('ainstall.checks.fix.manual.text')} />;
  }

  return (
    <Frame
      title={t(`ainstall.checks.title.${place}`)}
      sentence={t(`ainstall.checks.sentence.${place}`)}
      size="xl"
      onBack={onBack}
      note={t('ainstall.layout.canClose')}
      primary={
        checks && !blocking ? (
          <Button variant="primary" onClick={() => onNext()}>
            {t('admin.common.continue')}
          </Button>
        ) : undefined
      }
    >
      {error ? <Verdict tone="warn">{error}</Verdict> : null}
      {checks ? (
        <Panel as="section" className={styles.panelRows} aria-label={t(`ainstall.checks.title.${place}`)}>
          <ul className={styles.rows}>
            {checks.items.map((item) => (
              <li key={item.id} className={styles.row}>
                <span className={styles.rowIcon} data-state={item.state}>
                  <Icon name={item.state === 'ok' ? 'check' : 'alert'} size={16} />
                </span>
                <span className={styles.rowName}>{t(`ainstall.checks.name.${item.id}`)}</span>
                <span className={styles.rowValue}>{valueText(t, locale, item, checks)}</span>
              </li>
            ))}
          </ul>
        </Panel>
      ) : error ? null : (
        <p className={styles.hint}>{t('ainstall.checks.checking')}</p>
      )}
      {box}
      {(checks || error) && main?.fix !== 'downloadDocker' ? (
        <div className={styles.actions}>
          <Button onClick={() => void load()}>{t('ainstall.checks.recheck')}</Button>
        </div>
      ) : null}
    </Frame>
  );
}
