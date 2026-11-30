import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useLocation } from 'react-router';
import { describe, expect, it } from 'vitest';
import type { MockEvent } from '../bridge/mock';
import type { HeadlineKey, ProblemId, ServerSummary, StatusSnapshot, Tone } from '../bridge/types';
import { renderRoutes } from '../shell/testing';
import { ServerCard } from './ServerCard';
import { casa, rossi, scuola } from './sample';

const ago = (m: number) => new Date(Date.now() - m * 60_000).toISOString();

function Where() {
  const l = useLocation();
  return <output data-testid="where">{l.pathname + l.search}</output>;
}

function renderCard(server: ServerSummary, data: Parameters<typeof renderRoutes>[2] = {}) {
  return renderRoutes([{ path: '*', element: (<><ServerCard server={server} /><Where /></>) }], '/', data);
}

function withStatus(base: ServerSummary, patch: Partial<StatusSnapshot>): ServerSummary {
  return { ...base, status: { ...base.status!, checkedAt: ago(2), ...patch } };
}

interface Case {
  key: HeadlineKey;
  tone: Tone;
  params?: Record<string, string | number>;
  problem?: { id: ProblemId; action: NonNullable<ServerSummary['status']>['problems'][number]['action'] };
  update?: string;
  phrase: RegExp;
  action: string | null;
  ghost?: string;
}

// One card for each headline a status can carry: its sentence, its dot and its action.
const CASES: Case[] = [
  { key: 'checking', tone: 'unknown', phrase: /Controllo il server…/, action: null },
  { key: 'working', tone: 'work', params: { op: 'restart' }, phrase: /Riavvio il server/, action: 'Segui' },
  { key: 'installHalf', tone: 'unknown', problem: { id: 'installHalf', action: 'resume' }, phrase: /Installazione a metà/, action: 'Riprendi' },
  { key: 'rollbackFailed', tone: 'warn', params: { version: '2.5.0' }, problem: { id: 'rollbackFailed', action: 'retryRollback' }, phrase: /tornare alla 2\.5\.0/, action: 'Riprova il ritorno' },
  { key: 'vpsDown', tone: 'warn', params: { since: ago(120) }, problem: { id: 'vpsDown', action: 'recheck' }, phrase: /La VPS non risponde da 2 ore/, action: 'Ricontrolla' },
  { key: 'serverStopped', tone: 'warn', params: { since: ago(120) }, problem: { id: 'serverStopped', action: 'restartServer' }, phrase: /Non risponde da 2 ore/, action: 'Riavvia il server', ghost: 'Log' },
  { key: 'dockerOff', tone: 'warn', problem: { id: 'dockerOff', action: 'startDocker' }, phrase: /Docker non è acceso/, action: 'Accendi Docker' },
  { key: 'keyRefused', tone: 'warn', problem: { id: 'keyRefused', action: 'reenterPassword' }, phrase: /rifiutato la chiave/, action: 'Entra con la password' },
  { key: 'hostKeyChanged', tone: 'warn', problem: { id: 'hostKeyChanged', action: 'openAccess' }, phrase: /L’impronta della VPS è cambiata/, action: 'Apri Accesso' },
  { key: 'updateRolledBack', tone: 'warn', params: { from: '2.5.1' }, problem: { id: 'updateRolledBack', action: 'retryUpdate' }, phrase: /Aggiornamento annullato: è tornato alla 2\.5\.1/, action: 'Riprova' },
  { key: 'certExpiring', tone: 'warn', params: { days: 6 }, problem: { id: 'certExpiring', action: 'seeWhy' }, phrase: /Il certificato scade fra 6 giorni/, action: 'Vedi perché' },
  { key: 'googleInvalid', tone: 'warn', problem: { id: 'googleInvalid', action: 'changeGoogleKey' }, phrase: /non vale più/, action: 'Cambia la chiave' },
  { key: 'diskLow', tone: 'warn', params: { free: 3e9 }, problem: { id: 'diskLow', action: null }, phrase: /Restano .* sul disco/, action: null },
  { key: 'googleQuota', tone: 'warn', problem: { id: 'googleQuota', action: null }, phrase: /ha finito la quota/, action: null },
  { key: 'updateAvailable', tone: 'ok', params: { version: '2.5.1' }, update: '2.5.1', phrase: /C’è la versione 2\.5\.1/, action: 'Aggiorna alla 2.5.1', ghost: 'Novità' },
  { key: 'allGood', tone: 'ok', phrase: /Va tutto bene/, action: null },
];

describe('ServerCard', () => {
  it.each(CASES)('shows the $key headline', ({ key, tone, params, problem, update, phrase, action, ghost }) => {
    const server = withStatus(casa(), {
      tone,
      headline: { key, params: params ?? {} },
      problems: problem ? [{ id: problem.id, params: params ?? {}, action: problem.action }] : [],
      update: update ? { version: update } : null,
    });
    renderCard(server);
    const card = screen.getByRole('article');
    expect(card).toHaveTextContent(phrase);
    expect(card.querySelector('[data-tone]')).toHaveAttribute('data-tone', tone);
    const buttons = within(card).queryAllByRole('button');
    if (action === null) {
      expect(buttons).toHaveLength(0);
      if (key !== 'checking' && key !== 'working') expect(card).toHaveTextContent('Controllato 2 minuti fa');
    } else {
      expect(buttons[0]).toHaveTextContent(action);
      if (ghost) expect(buttons[1]).toHaveTextContent(ghost);
      else expect(buttons).toHaveLength(1);
    }
    // Amber only for the ones that ask for attention.
    expect(card.hasAttribute('data-warn') || card.querySelector('[data-warn]') !== null).toBe(tone === 'warn');
  });

  it('shows the four facts of a healthy server', () => {
    renderCard(casa());
    const card = screen.getByRole('article');
    expect(within(card).getByText('Versione').nextSibling).toHaveTextContent('2.5.1');
    expect(within(card).getByText('Indirizzo').nextSibling).toHaveTextContent('192.168.1.20:7842');
    expect(within(card).getByText('Disco').nextSibling).toHaveTextContent(/41.*GB.*liberi/);
    expect(within(card).getByText('Chiavi').nextSibling).toHaveTextContent('Google Books attiva');
    expect(within(card).getByText('Questo computer')).toBeInTheDocument();
  });

  it('shows the HTTPS of a server on a domain', () => {
    renderCard(rossi());
    const card = screen.getByRole('article');
    expect(within(card).getByText('HTTPS').nextSibling).toHaveTextContent(/^valido fino al \d+ \w+$/);
    expect(within(card).getByText('libri.famigliarossi.it')).toBeInTheDocument();
  });

  it('shows the last answer, the SSH and the server of a stopped one', () => {
    const server = withStatus(rossi(), {
      tone: 'warn',
      headline: { key: 'serverStopped', params: { since: ago(120) } },
      problems: [{ id: 'serverStopped', params: {}, action: 'restartServer' }],
    });
    renderCard(server);
    const card = screen.getByRole('article');
    expect(within(card).getByText('Ultima risposta')).toBeInTheDocument();
    expect(within(card).getByText('SSH').nextSibling).toHaveTextContent('la VPS risponde');
    expect(within(card).getByText('Server').nextSibling).toHaveTextContent('fermo');
    expect(within(card).queryByText('Versione')).not.toBeInTheDocument();
  });

  it('gives the primary look to Aggiorna and the quiet one to Novità', () => {
    renderCard(rossi());
    const update = screen.getByRole('button', { name: 'Aggiorna alla 2.5.1' });
    expect(update.className).toMatch(/primary/);
    expect(screen.getByRole('button', { name: 'Novità' }).className).toMatch(/ghost/);
  });

  it('takes the action to its route', async () => {
    renderCard(rossi());
    await userEvent.click(screen.getByRole('button', { name: 'Aggiorna alla 2.5.1' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/server/rossi/updates?confirm=2.5.1');
  });

  it('restarts the server with a call, not a route', async () => {
    const server = withStatus(rossi(), {
      tone: 'warn',
      headline: { key: 'serverStopped', params: { since: ago(120) } },
      problems: [{ id: 'serverStopped', params: {}, action: 'restartServer' }],
    });
    const { bridge } = renderCard(server, { data: { servers: [server] } });
    await userEvent.click(screen.getByRole('button', { name: 'Riavvia il server' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'serverRestart')).toBe(true));
    expect(screen.getByTestId('where')).toHaveTextContent(/^\/$/);
  });

  it('names the link for a screen reader with the name and the sentence', () => {
    renderCard(rossi());
    expect(screen.getByRole('link', { name: 'Libreria Rossi, C’è la versione 2.5.1' })).toHaveAttribute('href', '/server/rossi/overview');
  });

  it('shows «Controllo…» when the status is older than 15 minutes, or missing', () => {
    const old = { ...casa(), status: { ...casa().status!, checkedAt: ago(16) } };
    const { unmount } = renderCard(old);
    expect(screen.getByRole('article')).toHaveTextContent('Controllo…');
    expect(screen.getByRole('article').querySelector('[data-tone]')).toHaveAttribute('data-tone', 'unknown');
    expect(screen.queryByText('Versione')).not.toBeInTheDocument();
    unmount();
    renderCard({ ...casa(), status: null });
    expect(screen.getByRole('article')).toHaveTextContent('Controllo…');
  });

  it('shows a half installation, with its last step', () => {
    renderCard(scuola());
    const card = screen.getByRole('article');
    expect(card).toHaveTextContent('Installazione a metà');
    expect(within(card).getByText('Ultimo passo').nextSibling).toHaveTextContent('Indirizzo');
    expect(within(card).getByText('Lasciata').nextSibling).toHaveTextContent(/ieri, \d\d:\d\d/);
    expect(within(card).getByRole('button', { name: 'Riprendi' }).className).toMatch(/secondary/);
    expect(card.querySelector('[data-tone]')).toHaveAttribute('data-tone', 'unknown');
  });

  it('goes back to the installation with «Riprendi»', async () => {
    renderCard(scuola());
    await userEvent.click(screen.getByRole('button', { name: 'Riprendi' }));
    expect(screen.getByTestId('where')).toHaveTextContent('/add/scuola');
  });

  it('a_failed_abandon_shows_the_error', async () => {
    renderCard(scuola(), { data: { servers: [scuola()], errors: { installAbandon: 'io' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Lascia perdere' }));
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Lascia perdere' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(/\S/);
  });

  it('asks before giving up an installation', async () => {
    const { bridge } = renderCard(scuola(), { data: { servers: [scuola()] } });
    await userEvent.click(screen.getByRole('button', { name: 'Lascia perdere' }));
    const dialog = await screen.findByRole('dialog', { name: 'Lasciare perdere l’installazione?' });
    expect(bridge.calls.some((c) => c.method === 'installAbandon')).toBe(false);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Annulla' }));
    expect(bridge.calls.some((c) => c.method === 'installAbandon')).toBe(false);

    await userEvent.click(screen.getByRole('button', { name: 'Lascia perdere' }));
    await userEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Lascia perdere' }));
    await waitFor(() => expect(bridge.calls.some((c) => c.method === 'installAbandon' && c.args[0] === 'scuola')).toBe(true));
  });

  describe('while it works', () => {
    const step = (s: 'download' | 'verify' | 'snapshot' | 'switch', state: 'running' | 'done', fraction: number | null = null): MockEvent => ({
      type: 'progress',
      event: { serverId: 'rossi', op: 'update', step: s, state, fraction, bytes: null },
    });

    it('follows the live operation: the sentence, the step, the bar', async () => {
      renderCard(rossi(), {
        data: {
          servers: [rossi()],
          live: [step('download', 'done'), step('verify', 'done'), step('snapshot', 'done'), step('switch', 'running', 0.6)],
        },
      });
      // The sentence changes in a new element (it dissolves in): wait for the last one.
      await waitFor(() => expect(screen.getByText('Aggiorno alla 2.5.1')).toBeInTheDocument());
      expect(await screen.findByText('Avvio il server nuovo · passo 4 di 5')).toBeInTheDocument();
      expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '72');
      const card = screen.getByRole('article');
      expect(card.querySelector('[data-tone]')).toHaveAttribute('data-tone', 'work');
      expect(within(card).getByText('Versione').nextSibling).toHaveTextContent('2.5.0 → 2.5.1');
      expect(within(card).getByRole('button', { name: 'Segui' })).toBeInTheDocument();
      expect(within(card).queryByRole('button', { name: /Aggiorna/ })).not.toBeInTheDocument();
    });

    it('goes inside the server with «Segui»', async () => {
      renderCard(rossi(), { data: { servers: [rossi()], live: [step('switch', 'running', 0.2)] } });
      await userEvent.click(await screen.findByRole('button', { name: 'Segui' }));
      expect(screen.getByTestId('where')).toHaveTextContent('/server/rossi/overview');
    });

    it('checks the server again when the operation ends, and shows its facts', async () => {
      const after = { ...rossi().status!, checkedAt: ago(0), facts: { ...rossi().status!.facts, version: '2.5.1' }, update: null, headline: { key: 'allGood' as const, params: {} } };
      const health: MockEvent = { type: 'progress', event: { serverId: 'rossi', op: 'update', step: 'health', state: 'done', fraction: null, bytes: null }, delayMs: 30 };
      const { bridge } = renderCard(rossi(), {
        data: { servers: [rossi()], checks: { rossi: after }, live: [step('download', 'done'), step('switch', 'running', 0.5), health] },
      });
      await screen.findByText('Aggiorno alla 2.5.1');
      // The last step is done: the card asks for the status again, and the events are forgotten.
      await waitFor(() => expect(bridge.calls.filter((c) => c.method === 'serverCheck').length).toBeGreaterThan(1));
      await waitFor(() => expect(screen.queryByText('Aggiorno alla 2.5.1')).not.toBeInTheDocument());
    });
  });

  it('moves only with opacity and transform, where motion is allowed', () => {
    const css = readFileSync(join(__dirname, 'ServerCard.module.css'), 'utf8');
    const allowed = css.slice(css.indexOf('prefers-reduced-motion: no-preference'));
    expect(allowed).toContain('animation: swap var(--bk-dur) var(--bk-ease)');
    expect(allowed).toMatch(/opacity: 0;\s*transform: translateY/);
    expect(css.slice(0, css.indexOf('prefers-reduced-motion'))).not.toMatch(/animation|transition/);
    expect(css).toContain('color-mix(in srgb, var(--bk-warn) 55%, var(--bk-border))');
  });
});
