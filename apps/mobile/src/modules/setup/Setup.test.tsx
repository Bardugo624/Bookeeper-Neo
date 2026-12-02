import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { renderMobile } from '../../app/testing';
import type { MobileModule } from '../../app/types';
import { fakePlatform, type FakePlatform, type Handler } from '../../platform/testing';
import { SESSION_KEY } from '../../session';
import { ME, ok, pair } from '../../session/fixtures';
import { module as setupModule } from './routes';
import { SetupRoute } from './SetupRoute';

const SETUP = '/api/v1/setup';
const AUTH = {
  library: { id: 'l9', name: 'Casa Verdi' },
  user: ME.user,
  session: { access_token: 'new-access', refresh_token: 'new-refresh', device_id: 'd9', expires_in: 900 },
};
const search: MobileModule = {
  id: 'search',
  routes: [{ path: '/search', element: <p>Cerca qui</p> }],
  tab: { labelKey: 'test.search', icon: 'search', to: '/search', order: 10 },
};
const err = (status: number, code: string) => ({ status, body: { error_code: code, message: 'x' } });

function platformWith(post: Handler = () => ok(AUTH), needsSetup = true): FakePlatform {
  return fakePlatform({
    handler: (c) =>
      c.path === SETUP && c.method === 'GET'
        ? ok({ needs_setup: needsSetup, code_required: true })
        : c.path === SETUP
          ? post(c)
          : c.path === '/api/v1/me'
            ? ok(ME)
            : err(404, 'not_found'),
  });
}
const posts = (p: FakePlatform) => p.fake.calls.filter((c) => c.path === SETUP && c.method === 'POST');
const open = (p: FakePlatform, route: string) => renderMobile({ platform: p, modules: [setupModule, search], route });
const LINK = '/setup?code=K7Q2-AB12-CD34';

async function fill(over: Partial<Record<string, string>> = {}) {
  const v = { l: 'Casa Verdi', n: 'Anna', e: 'anna@example.org', p: 'password-lunga', r: 'password-lunga', ...over };
  const u = userEvent.setup();
  await u.type(await screen.findByLabelText('Nome della libreria'), v.l!);
  await u.type(screen.getByLabelText('Il tuo nome'), v.n!);
  await u.type(screen.getByLabelText('Email'), v.e!);
  await u.type(screen.getByLabelText('Password'), v.p!);
  await u.type(screen.getByLabelText('Ripeti la password'), v.r!);
  await u.click(screen.getByRole('button', { name: 'Crea la libreria' }));
}

describe('setup', () => {
  it('without_code_explains', async () => {
    open(platformWith(), '/setup');
    expect(await screen.findByText(/apri dal telefono il link del primo invito/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Crea la libreria' })).toBeNull();
  });

  it('masks_the_code', async () => {
    open(platformWith(), LINK);
    expect(await screen.findByRole('heading', { name: 'Crea la tua libreria' })).toBeInTheDocument();
    expect(screen.getByText('Diventi il proprietario: potrai invitare gli altri.')).toBeInTheDocument();
    expect(screen.getByText('K7Q2-••••-••••')).toBeInTheDocument();
    expect(screen.queryByText(/AB12/)).toBeNull();
  });

  it('validates_the_fields', async () => {
    const p = platformWith();
    open(p, LINK);
    await fill({ l: 'x'.repeat(81), e: 'anna', p: 'corta', r: 'altra' });
    expect(await screen.findByText('Al massimo 80 caratteri.')).toBeInTheDocument();
    expect(screen.getByText('Scrivi un’email valida.')).toBeInTheDocument();
    expect(screen.getByText('Almeno 8 caratteri.')).toBeInTheDocument();
    expect(screen.getByText('Le due password non coincidono.')).toBeInTheDocument();
    expect(p.fake.calls.filter((c) => c.path === SETUP)).toHaveLength(0);
  });

  it('a_code_creates_another_library_on_a_server_that_has_one', async () => {
    // The server decides with the code: one that has libraries still makes a new one.
    const p = platformWith(() => ok(AUTH), false);
    open(p, LINK);
    await fill();
    expect(await screen.findByText('Cerca qui')).toBeInTheDocument();
    expect(posts(p)).toHaveLength(1);
  });

  it('a_closed_setup_is_explained', async () => {
    open(platformWith(() => err(409, 'setup_closed'), false), LINK);
    await fill();
    expect(await screen.findByText('Questa libreria esiste già. Chiedi un invito a chi la gestisce.')).toBeInTheDocument();
  });

  it('creates_the_library_and_signs_in', async () => {
    const p = platformWith();
    const { router } = open(p, LINK);
    await fill();
    expect(await screen.findByText('Cerca qui')).toBeInTheDocument();
    expect(posts(p)).toHaveLength(1);
    expect(posts(p)[0]!.body).toEqual({
      setup_code: 'K7Q2-AB12-CD34',
      library_name: 'Casa Verdi',
      display_name: 'Anna',
      email: 'anna@example.org',
      password: 'password-lunga',
      device_name: 'iPhone · Safari',
      device_kind: 'mobile',
    });
    expect(router.state.location.pathname).toBe('/search');
    expect(JSON.parse(p.storage.get(SESSION_KEY)!)).toMatchObject({ access_token: 'new-access', device_id: 'd9' });
  });

  it('an_invalid_code_is_explained', async () => {
    open(platformWith(() => err(403, 'setup_code_invalid')), LINK);
    await fill();
    expect(
      await screen.findByText('Il codice non vale più: chiedine uno nuovo a chi ha installato il server.'),
    ).toBeInTheDocument();
    await waitFor(() => expect(screen.getByRole('button', { name: 'Crea la libreria' })).toBeEnabled());
  });

  it('an_open_session_shows_already_paired', async () => {
    const p = platformWith();
    pair(p.storage);
    // The session gate sends a paired phone away from public pages, so the page is mounted as a tab route here.
    const asRoute: MobileModule = { id: 'setup', routes: [{ path: '/setup', element: <SetupRoute /> }] };
    renderMobile({ platform: p, modules: [asRoute, search], route: LINK });
    expect(await screen.findByText(/già collegato a/)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Crea la libreria' })).toBeNull();
  });
});
