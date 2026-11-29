import { render, screen, within } from '@testing-library/react';
import { createMemoryRouter, RouterProvider } from 'react-router';
import type { ProviderStats } from '@bookeeper/api';
import { beforeEach, describe, expect, it } from 'vitest';
import { AppProviders } from '../../../../app/AppProviders';
import { resetLocalePreferenceForTest } from '../../../../app/i18n';
import { buildRoutes } from '../../../../app/routes';
import { fakeConnection, fakePlatform } from '../../../../platform/testing';
import { useSession } from '../../../../session';
import { ME, ok } from '../../../../session/fixtures';
import { module } from '../../routes';
import { collectSections } from '../../sections';
import { setSystemLanguage } from '../../testkit';

const stat = (id: string, over: Partial<ProviderStats> = {}): ProviderStats => ({
  id,
  avg_ms: 0,
  calls: 0,
  configured: true,
  empty: 0,
  failed: 0,
  found: 0,
  ...over,
});

function renderLookup(providers: ProviderStats[]) {
  const platform = fakePlatform({
    connections: { active: 'c1', items: [fakeConnection()] },
    handler: (r) => {
      const p = r.path.split('?')[0];
      if (p === '/api/v1/me') return ok(ME);
      if (p === '/api/v1/lookup/stats') return ok({ providers, since: 1_700_000_000 });
      return { status: 404, body: { error_code: 'not_found', message: 'x' } };
    },
  });
  setSystemLanguage('it-IT');
  useSession.setState({ status: 'loading', connection: null, me: null, platform: null });
  const router = createMemoryRouter(buildRoutes([module]), { initialEntries: ['/settings/lookup'] });
  render(
    <AppProviders platform={platform}>
      <RouterProvider router={router} />
    </AppProviders>,
  );
}

beforeEach(() => {
  localStorage.clear();
  resetLocalePreferenceForTest();
});

const rowOf = async (name: string) => within((await screen.findByText(name)).closest('tr') as HTMLElement);

describe('lookup stats', () => {
  it('lists_each_source_with_found_and_average_time', async () => {
    renderLookup([stat('sbn', { calls: 30, found: 12, avg_ms: 800 }), stat('google-books', { calls: 4, found: 4, avg_ms: 1250 })]);
    const row = await rowOf('SBN (catalogo nazionale)');
    expect(row.getByText('Attiva')).toBeTruthy();
    expect(row.getByText('12 su 30')).toBeTruthy();
    expect(row.getByText('0,8 s')).toBeTruthy();
    expect((await rowOf('Google Books')).getByText('4 su 4')).toBeTruthy();
    expect(screen.getByText('Dall\'avvio del server.')).toBeTruthy();
  });

  it('a_paused_source_says_until_when', async () => {
    const until = Math.floor(Date.now() / 1000) + 3600;
    renderLookup([stat('loc', { calls: 3, found: 1, avg_ms: 500, paused_until: until })]);
    const time = new Intl.DateTimeFormat('it', { hour: '2-digit', minute: '2-digit' }).format(new Date(until * 1000));
    const row = await rowOf('Library of Congress');
    expect(row.getByText(`In pausa fino alle ${time}`)).toBeTruthy();
  });

  it('an_unconfigured_source_says_key_to_configure', async () => {
    renderLookup([stat('google-books', { configured: false })]);
    expect((await rowOf('Google Books')).getByText('Chiave da configurare')).toBeTruthy();
  });

  it('a_source_never_called_shows_a_dash', async () => {
    renderLookup([stat('open-library')]);
    const row = await rowOf('Open Library');
    expect(row.getAllByText('—')).toHaveLength(2);
  });

  it('the_section_shows_on_every_platform', () => {
    expect(collectSections({ role: 'owner', platform: 'tauri' }).map((s) => s.id)).toContain('lookup');
    expect(collectSections({ role: 'owner', platform: 'browser' }).map((s) => s.id)).toContain('lookup');
  });

  it('guests_do_not_see_the_section', () => {
    expect(collectSections({ role: 'guest', platform: 'tauri' }).map((s) => s.id)).not.toContain('lookup');
    expect(collectSections({ role: null, platform: 'tauri' }).map((s) => s.id)).not.toContain('lookup');
  });

  it('states_are_kit_tags', async () => {
    const until = Math.floor(Date.now() / 1000) + 3600;
    renderLookup([stat('sbn'), stat('loc', { paused_until: until }), stat('google-books', { configured: false })]);
    const active = (await rowOf('SBN (catalogo nazionale)')).getByText('Attiva');
    expect(active.className).toMatch(/ok/);
    const paused = (await rowOf('Library of Congress')).getByText(/In pausa fino alle/);
    expect(paused.className).toMatch(/warn/);
    const notSet = (await rowOf('Google Books')).getByText('Chiave da configurare');
    expect(notSet.className).toMatch(/neutral/);
  });

  it('numbers_are_right_aligned', async () => {
    renderLookup([stat('sbn', { calls: 30, found: 12, avg_ms: 800 })]);
    const row = await rowOf('SBN (catalogo nazionale)');
    expect(row.getByText('12 su 30').closest('td')?.className).toMatch(/end/);
    expect(row.getByText('0,8 s').closest('td')?.className).toMatch(/end/);
  });

  it('loading_shows_three_line_skeletons', () => {
    const platform = fakePlatform({
      connections: { active: 'c1', items: [fakeConnection()] },
      handler: (r) => (r.path.split('?')[0] === '/api/v1/me' ? ok(ME) : new Promise(() => {}) as never),
    });
    setSystemLanguage('it-IT');
    useSession.setState({ status: 'loading', connection: null, me: null, platform: null });
    const router = createMemoryRouter(buildRoutes([module]), { initialEntries: ['/settings/lookup'] });
    const { container } = render(
      <AppProviders platform={platform}>
        <RouterProvider router={router} />
      </AppProviders>,
    );
    return screen.findByText('Fonti ISBN', { selector: 'h2, h3' }).then(() => {
      const busy = container.querySelector('[aria-busy="true"]');
      expect(busy?.querySelectorAll('[class*="line"]')).toHaveLength(3);
    });
  });

  it('all_seven_sources_have_names', async () => {
    const ids = ['sbn', 'google-books', 'open-library', 'loc', 'bne', 'bnf', 'dnb'];
    renderLookup(ids.map((id) => stat(id)));
    await screen.findByRole('table');
    const names = screen.getAllByRole('row').slice(1).map((r) => within(r).getAllByRole('cell')[0]?.textContent ?? '');
    expect(names).toHaveLength(7);
    for (const n of names) expect(ids).not.toContain(n);
  });
});
