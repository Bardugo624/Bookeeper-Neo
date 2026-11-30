import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { MockData, TlsInfo } from '../../../bridge';
import { rossi } from '../../../list/sample';
import { renderRoutes } from '../../../shell/testing';
import { DomainArea } from './DomainArea';

const tls = (over: Partial<TlsInfo>): TlsInfo => ({
  kind: 'webpki',
  domain: 'libri.famigliarossi.it',
  issuer: 'Let’s Encrypt',
  notAfter: '2027-02-27T10:00:00Z',
  fingerprint: '3A:9F:C2:71',
  phrase: null,
  managedBy: 'admin',
  email: 'marta@famigliarossi.it',
  lastRenewalError: null,
  ...over,
});

const routes = [{ path: '/server/:id/domain', element: <DomainArea /> }];
const open = (data: Partial<MockData>) => renderRoutes(routes, '/server/rossi/domain', { data: { servers: [rossi()], ...data } });

describe('DomainArea', () => {
  it('admin_caddy_offers_retry_and_change', async () => {
    const { bridge } = open({ tls: tls({ lastRenewalError: 'timeout sulla porta 80' }) });
    expect(await screen.findByText('libri.famigliarossi.it')).toBeInTheDocument();
    expect(screen.getByText(/Dato da Let’s Encrypt · valido fino al/)).toBeInTheDocument();
    expect(screen.getByText('3A:9F:C2:71')).toBeInTheDocument();
    expect(screen.getByText('marta@famigliarossi.it')).toBeInTheDocument();
    expect(screen.getByText('timeout sulla porta 80')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cambia dominio' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Riprova il rinnovo' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'caddyRestart')).toBe(true));
  });

  it('change_domain_checks_dns_first', async () => {
    const { bridge } = open({
      tls: tls({}),
      domainCheck: { domain: '', addresses: ['203.0.113.24'], pointsHere: true, port80: 'free', port443: 'free', busyBy: null },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Cambia dominio' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.type(within(dialog).getByLabelText('Nuovo dominio'), 'biblioteca.rossi.it');
    const confirm = within(dialog).getAllByRole('button', { name: 'Cambia dominio' }).at(-1)!;
    expect(confirm).toBeDisabled();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Controlla il dominio' }));
    expect(await within(dialog).findByText(/biblioteca.rossi.it punta a questa VPS/)).toBeInTheDocument();
    expect(bridge.calls.some((c) => c.method === 'domainChange')).toBe(false);
    await userEvent.click(confirm);
    await waitFor(() => expect(bridge.calls.find((c) => c.method === 'domainChange')?.args).toEqual(['rossi', 'biblioteca.rossi.it', 'marta@famigliarossi.it']));
  });

  it('external_is_read_only', async () => {
    open({ tls: tls({ managedBy: 'external' }) });
    expect(await screen.findByText('Il server web non lo gestisco io')).toBeInTheDocument();
    expect(screen.getByText('https://libri.famigliarossi.it')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Cambia dominio' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Riprova il rinnovo' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Dettagli tecnici' }));
    expect(screen.getByText(/reverse_proxy 127.0.0.1:7842/)).toBeInTheDocument();
    expect(screen.getByText(/proxy_pass http:\/\/127.0.0.1:7842;/)).toBeInTheDocument();
  });

  it('home_shows_the_phrase', async () => {
    open({
      tls: tls({ kind: 'self', managedBy: 'server', domain: null, issuer: null, phrase: 'tavolo luna ponte rosso', fingerprint: 'AB:CD:EF' }),
    });
    expect(await screen.findByText('tavolo luna ponte rosso')).toBeInTheDocument();
    expect(screen.getByText('Le app mostrano la stessa frase al primo collegamento: se è uguale, il server è il tuo.')).toBeInTheDocument();
    expect(screen.getByText('AB:CD:EF')).toBeInTheDocument();
  });
});
