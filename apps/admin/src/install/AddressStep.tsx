import { useEffect, useMemo, useState } from 'react';
import { Button, Field, Icon, Input, Tag } from '@bookeeper/ui/base';
import { useBridge } from '../bridge';
import type { AddressChoice, DomainCheck, Place, ServerId, ServerSummary, TechLine } from '../bridge/types';
import { TechDetails } from '../kit';
import { useT, type Translate } from '../shell/i18n';
import type { AddressDraft } from './ChecksStep';
import { Choice, Frame, Verdict } from './parts';
import { errorText } from './record';
import styles from './install.module.css';

/** How long the domain must stay still before it is looked up. */
export const DOMAIN_DEBOUNCE_MS = 500;
export const DEFAULT_PORT = 7842;

const DOMAIN = /^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$/i;

export function validDomain(text: string): boolean {
  return DOMAIN.test(text.trim());
}

/** `https://` unless the address already says otherwise, no trailing slash; null when it cannot be an address. */
export function publicAddress(raw: string): string | null {
  const text = raw.trim();
  if (text === '') return null;
  const full = /^https?:\/\//i.test(text) ? text : /^[a-z][a-z0-9+.-]*:\/\//i.test(text) ? '' : `https://${text}`;
  try {
    const url = new URL(full);
    if (!url.hostname.includes('.') && url.hostname !== 'localhost') return null;
  } catch {
    return null;
  }
  return full.replace(/\/+$/, '');
}

type Lookup = { state: 'idle' } | { state: 'checking' } | { state: 'done'; result: DomainCheck } | { state: 'failed' };

function lookupVerdict(t: Translate, lookup: Lookup): { tone: 'ok' | 'warn' | 'quiet'; text: string } | null {
  if (lookup.state === 'idle') return null;
  if (lookup.state === 'checking') return { tone: 'quiet', text: t('ainstall.address.domainCheck.checking') };
  if (lookup.state === 'failed') return { tone: 'warn', text: t('ainstall.address.domainCheck.failed') };
  const r = lookup.result;
  if (r.addresses.length === 0) return { tone: 'warn', text: t('ainstall.address.domainCheck.notFound') };
  if (!r.pointsHere) return { tone: 'warn', text: t('ainstall.address.domainCheck.notHere', { addresses: r.addresses.join(', ') }) };
  if (r.port80 === 'busy' || r.port443 === 'busy') {
    return { tone: 'warn', text: r.busyBy ? t('ainstall.address.domainCheck.busy', { busyBy: r.busyBy }) : t('ainstall.address.domainCheck.busyUnknown') };
  }
  return { tone: 'ok', text: t('ainstall.address.domainCheck.ok') };
}

/** The example lines for a web server in front of Bookeeper. */
export function proxyExamples(serverId: ServerId, host: string): TechLine[] {
  const lines = [
    '# Caddy',
    `${host} {`,
    '    reverse_proxy 127.0.0.1:7842',
    '}',
    '',
    '# nginx',
    'server {',
    `    server_name ${host};`,
    '    location / {',
    '        proxy_pass http://127.0.0.1:7842;',
    '        proxy_set_header Host $host;',
    '        proxy_set_header X-Forwarded-Proto $scheme;',
    '    }',
    '}',
  ];
  return lines.map((text) => ({ serverId, op: 'install', kind: 'out', text }));
}

export interface AddressStepProps {
  id: ServerId;
  place: Place;
  server: ServerSummary | null;
  draft: AddressDraft;
  onBack?: () => void;
  onDone(address: AddressChoice): void;
}

/** «Indirizzo»: on a VPS the domain with Caddy or an existing web server; at home the address of this computer and the port. */
export function AddressStep({ id, place, server, draft, onBack, onDone }: AddressStepProps) {
  const t = useT();
  const bridge = useBridge();
  const saved = server?.address ?? null;
  const [kind, setKind] = useState<'caddy' | 'external'>(draft.external || saved?.kind === 'external' ? 'external' : 'caddy');
  const [domain, setDomain] = useState(saved?.kind === 'caddy' ? saved.domain : '');
  const [email, setEmail] = useState(saved?.kind === 'caddy' ? (saved.email ?? '') : '');
  const [publicUrl, setPublicUrl] = useState(saved?.kind === 'external' ? saved.publicUrl : '');
  const [addresses, setAddresses] = useState<string[] | null>(null);
  const [lanIp, setLanIp] = useState(saved?.kind === 'home' ? saved.lanIp : '');
  const [port, setPort] = useState(String(draft.port ?? (saved?.kind === 'home' ? saved.port : DEFAULT_PORT)));
  const [lookup, setLookup] = useState<Lookup>({ state: 'idle' });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // The domain is looked up while it is written, when it has been still for a moment.
  useEffect(() => {
    if (place !== 'vps' || kind !== 'caddy' || !validDomain(domain)) {
      setLookup({ state: 'idle' });
      return;
    }
    let alive = true;
    setLookup({ state: 'checking' });
    const timer = setTimeout(() => {
      bridge.checkDomain(id, domain.trim()).then(
        (result) => alive && setLookup({ state: 'done', result }),
        () => alive && setLookup({ state: 'failed' }),
      );
    }, DOMAIN_DEBOUNCE_MS);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [bridge, id, place, kind, domain]);

  useEffect(() => {
    if (place !== 'local') return;
    let alive = true;
    bridge.localAddresses().then(
      (list) => {
        if (!alive) return;
        setAddresses(list);
        setLanIp((now) => now || list[0] || '');
      },
      () => alive && setAddresses([]),
    );
    return () => {
      alive = false;
    };
  }, [bridge, place]);

  const portNumber = Number.isInteger(Number(port)) && Number(port) >= 1 && Number(port) <= 65535 ? Number(port) : null;
  const externalUrl = publicAddress(publicUrl);
  const choice = useMemo((): AddressChoice | null => {
    if (place === 'local') return lanIp.trim() && portNumber !== null ? { kind: 'home', lanIp: lanIp.trim(), port: portNumber } : null;
    if (kind === 'caddy') return validDomain(domain) ? { kind: 'caddy', domain: domain.trim(), email: email.trim() === '' ? null : email.trim() } : null;
    return externalUrl ? { kind: 'external', publicUrl: externalUrl } : null;
  }, [place, kind, lanIp, portNumber, domain, email, externalUrl]);

  const submit = async () => {
    if (!choice) return;
    setBusy(true);
    setError(null);
    try {
      await bridge.installSetAddress(id, choice);
      onDone(choice);
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
    }
  };

  const verdict = lookupVerdict(t, lookup);
  let host = 'libri.example.it';
  try {
    if (externalUrl) host = new URL(externalUrl).hostname;
  } catch {
    // The example keeps its placeholder.
  }

  return (
    <Frame
      title={t('ainstall.address.title')}
      sentence={t(`ainstall.address.sentence.${place}`)}
      onBack={onBack}
      primary={
        <Button variant="primary" disabled={choice === null} loading={busy} loadingLabel={t('admin.common.continue')} onClick={() => void submit()}>
          {t('admin.common.continue')}
        </Button>
      }
    >
      {place === 'vps' ? (
        <fieldset className={styles.choices} aria-label={t('ainstall.address.choiceLabel')}>
          <Choice
            name="address"
            checked={kind === 'caddy'}
            onSelect={() => setKind('caddy')}
            title={t('ainstall.address.caddy.title')}
            tag={<Tag tone="ok">{t('ainstall.address.caddy.recommended')}</Tag>}
            description={t('ainstall.address.caddy.text')}
          >
            <Field label={t('ainstall.address.caddy.domain')}>
              <Input value={domain} autoCapitalize="none" spellCheck={false} onChange={(e) => setDomain(e.target.value)} />
            </Field>
            {verdict ? (
              <div aria-live="polite">
                <Verdict tone={verdict.tone}>{verdict.text}</Verdict>
              </div>
            ) : null}
            <Field label={t('ainstall.address.caddy.email')}>
              <Input type="email" value={email} autoCapitalize="none" spellCheck={false} onChange={(e) => setEmail(e.target.value)} />
            </Field>
          </Choice>
          <Choice
            name="address"
            checked={kind === 'external'}
            onSelect={() => setKind('external')}
            title={t('ainstall.address.external.title')}
            description={t('ainstall.address.external.text')}
          >
            <Field label={t('ainstall.address.external.url')} description={t('ainstall.address.external.urlHint')}>
              <Input value={publicUrl} autoCapitalize="none" spellCheck={false} onChange={(e) => setPublicUrl(e.target.value)} />
            </Field>
            <p className={styles.hint}>{t('ainstall.address.external.details')}</p>
            <TechDetails lines={proxyExamples(id, host)} />
          </Choice>
        </fieldset>
      ) : (
        <>
          <p className={styles.hint}>{t('ainstall.address.home.text')}</p>
          {addresses !== null && addresses.length > 1 ? (
            <fieldset className={styles.choices} aria-label={t('ainstall.address.home.address')}>
              {addresses.map((ip) => (
                <Choice
                  key={ip}
                  name="lan"
                  checked={lanIp === ip}
                  onSelect={() => setLanIp(ip)}
                  title={ip}
                  description={t('ainstall.address.home.url', { ip, port })}
                />
              ))}
            </fieldset>
          ) : addresses !== null && addresses.length === 0 ? (
            <Field label={t('ainstall.address.home.address')}>
              <Input value={lanIp} inputMode="decimal" onChange={(e) => setLanIp(e.target.value)} />
            </Field>
          ) : null}
          <div className={styles.fieldsTwo}>
            <div>
              <p className={styles.mono}>{lanIp ? t('ainstall.address.home.url', { ip: lanIp, port }) : ''}</p>
            </div>
            <Field label={t('ainstall.address.home.port')} error={portNumber === null ? t('admin.errors.invalid_input') : undefined}>
              <Input value={port} inputMode="numeric" onChange={(e) => setPort(e.target.value)} />
            </Field>
          </div>
        </>
      )}
      {error ? (
        <p className={styles.error} role="alert">
          <Icon name="alert" size={14} /> {error}
        </p>
      ) : null}
    </Frame>
  );
}
