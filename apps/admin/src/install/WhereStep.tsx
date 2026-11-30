import { useEffect, useState } from 'react';
import { Button, Field, Icon, Input } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import type { Place, ServerId, ServerSummary, Vps } from '../bridge/types';
import { useT } from '../shell/i18n';
import { errorText } from './record';
import { Choice, Frame } from './parts';
import styles from './install.module.css';

export interface WhereResult {
  id: ServerId;
  place: Place;
  name: string;
  vps: Vps | null;
}

export interface WhereStepProps {
  mode: 'install' | 'connect';
  /** The record of the server, once it exists: then the step only shows what was chosen. */
  server: ServerSummary | null;
  /** The server being made, when the route names one. */
  id: ServerId | undefined;
  servers: ServerSummary[];
  initialPlace: Place | null;
  onBack?: () => void;
  /** The side column follows the choice. */
  onPlace?: (place: Place) => void;
  onDone(result: WhereResult): void;
}

function validPort(text: string): number | null {
  const n = Number(text);
  return Number.isInteger(n) && n >= 1 && n <= 65535 ? n : null;
}

/** «Dove»: this computer or a VPS, the name in the list, and for a VPS the address, the port and the user. */
export function WhereStep({ mode, server, id, servers, initialPlace, onBack, onPlace, onDone }: WhereStepProps) {
  const t = useT();
  const bridge = useBridge();
  const fixed = server !== null;
  const localTaken = servers.some((s) => s.place === 'local' && s.id !== id && s.install === null);
  const [place, setPlace] = useState<Place>(server?.place ?? (initialPlace === 'local' && !localTaken ? 'local' : initialPlace === 'vps' || localTaken ? 'vps' : 'local'));
  const defaultName = (p: Place) => t(p === 'local' ? 'ainstall.where.nameLocal' : 'ainstall.where.nameVps');
  const [name, setName] = useState(server?.name ?? defaultName(place));
  const [nameTouched, setNameTouched] = useState(fixed);
  const [host, setHost] = useState(server?.vps?.host ?? '');
  const [port, setPort] = useState(String(server?.vps?.port ?? 22));
  const [user, setUser] = useState(server?.vps?.user ?? 'root');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => onPlace?.(place), [place, onPlace]);

  const choose = (p: Place) => {
    setPlace(p);
    if (!nameTouched) setName(defaultName(p));
  };

  const portNumber = validPort(port);
  const ready = name.trim() !== '' && (place === 'local' || (host.trim() !== '' && portNumber !== null && user.trim() !== ''));

  const submit = async () => {
    const vps: Vps | null = place === 'vps' ? { host: host.trim(), port: portNumber ?? 22, user: user.trim() } : null;
    if (server && id) {
      onDone({ id, place: server.place, name: server.name, vps: server.vps });
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const newId = await bridge.installStart(place, name.trim(), vps);
      onDone({ id: newId, place, name: name.trim(), vps });
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
    }
  };

  const connect = mode === 'connect';
  return (
    <Frame
      title={t(connect ? 'ainstall.where.connectTitle' : 'ainstall.where.title')}
      sentence={t(connect ? 'ainstall.where.connectSentence' : 'ainstall.where.sentence')}
      onBack={onBack}
      primary={
        <Button variant="primary" disabled={!ready} loading={busy} loadingLabel={t('admin.common.continue')} onClick={() => void submit()}>
          {t('admin.common.continue')}
        </Button>
      }
    >
      <fieldset className={`${styles.choices} ${styles.places}`} aria-label={t('ainstall.where.choiceLabel')}>
        <Choice
          name="place"
          checked={place === 'local'}
          onSelect={() => choose('local')}
          disabled={(localTaken && !fixed) || (fixed && server.place !== 'local')}
          title={t('ainstall.where.local.title')}
          description={localTaken && !fixed ? t('ainstall.where.local.taken') : t('ainstall.where.local.text')}
        />
        <Choice
          name="place"
          checked={place === 'vps'}
          onSelect={() => choose('vps')}
          disabled={fixed && server.place !== 'vps'}
          title={t('ainstall.where.vps.title')}
          description={t('ainstall.where.vps.text')}
        />
      </fieldset>
      <Field label={t('ainstall.where.name')}>
        <Input
          value={name}
          maxLength={80}
          readOnly={fixed}
          onChange={(e) => {
            setName(e.target.value);
            setNameTouched(true);
          }}
        />
      </Field>
      {place === 'vps' ? (
        <>
          <div className={styles.fields}>
            <Field label={t('ainstall.where.host')}>
              <Input value={host} readOnly={fixed} autoCapitalize="none" spellCheck={false} onChange={(e) => setHost(e.target.value)} />
            </Field>
            <Field label={t('ainstall.where.port')} error={portNumber === null ? t('admin.errors.invalid_input') : undefined}>
              <Input value={port} readOnly={fixed} inputMode="numeric" onChange={(e) => setPort(e.target.value)} />
            </Field>
            <Field label={t('ainstall.where.user')}>
              <Input value={user} readOnly={fixed} autoCapitalize="none" spellCheck={false} onChange={(e) => setUser(e.target.value)} />
            </Field>
          </div>
          <p className={styles.hint}>{t('ainstall.where.hostHint')} {t('ainstall.where.userHint')}</p>
        </>
      ) : null}
      {error ? (
        <p className={styles.error} role="alert">
          <Icon name="alert" size={14} /> {error}
        </p>
      ) : null}
    </Frame>
  );
}
