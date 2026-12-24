import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { LocaleProvider } from '../../app';
import { FieldChoices } from './FieldChoices';
import { ok } from '../../session/fixtures';
import { tagHandler } from '../tags/testkit';
import { deweyGenre } from './deweyGenre';
import { installIntersectionObserver } from './testkit';
import { ISBN, METADATA, lookUp, openGroup, openNewBook, renderWithWrites } from './writeKit';

const menuProps: Array<{ collisionBoundary?: unknown }> = [];
vi.mock('@bookeeper/ui/overlays', async (orig) => {
  const mod = await orig<typeof import('@bookeeper/ui/overlays')>();
  return {
    ...mod,
    Menu: (props: Parameters<typeof mod.Menu>[0]) => {
      menuProps.push(props);
      return mod.Menu(props);
    },
  };
});

beforeEach(() => {
  localStorage.clear();
  installIntersectionObserver();
});
afterEach(() => vi.unstubAllGlobals());

const REPORT = `GET /api/v1/lookup/isbn/${ISBN}/report`;
const providers = [{ id: 'google-books', status: 'found' }, { id: 'open-library', status: 'found' }];

const withMeta = (extra: Record<string, unknown>) => ({
  ...METADATA,
  alternatives: [],
  field_sources: { title: 'google-books', publisher: 'google-books' },
  subjects: [],
  dewey: null,
  ...extra,
});

/** The tag routes answered by an in-memory list, beside the lookup. */
function routesFor(metadata: unknown, tags: Array<{ id: string; name: string; color: string; book_count: number }> = []) {
  const handler = tagHandler({ tags });
  const tagRoute = (r: { method: string; path: string; body?: unknown }) => handler(r) ?? { status: 404, body: {} };
  return {
    [REPORT]: () => ok({ metadata, providers }),
    'GET /api/v1/tags': tagRoute,
    'POST /api/v1/tags': tagRoute,
  };
}

async function lookedUp(metadata: unknown, tags?: Parameters<typeof routesFor>[1]) {
  renderWithWrites({ books: [] }, routesFor(metadata, tags));
  await openNewBook();
  await lookUp();
  await screen.findByRole('textbox', { name: 'Titolo' });
  await waitFor(() => expect(screen.getByRole('textbox', { name: 'Titolo' })).toHaveValue('Il nome della rosa'));
}

const ALTERNATIVES = [
  { field: 'publisher', value: 'Mondadori', source: 'open-library' },
  { field: 'publisher', value: 'Einaudi', source: 'sbn' },
];

describe('other versions of a field', () => {
  it('a_field_with_alternatives_offers_other_versions', async () => {
    await lookedUp(withMeta({ alternatives: ALTERNATIVES }));
    await userEvent.click(await screen.findByRole('button', { name: 'Altre versioni (2)' }));
    const items = await screen.findAllByRole('menuitem');
    expect(items.map((i) => i.textContent)).toEqual([
      'Bompiani · Google Books',
      'Mondadori · Open Library',
      'Einaudi · SBN (catalogo nazionale)',
    ]);
  });

  it('the_version_in_use_has_the_check', async () => {
    await lookedUp(withMeta({ alternatives: ALTERNATIVES }));
    await userEvent.click(await screen.findByRole('button', { name: 'Altre versioni (2)' }));
    const items = await screen.findAllByRole('menuitem');
    expect(items[0].querySelector('svg')).not.toBeNull();
    expect(items[1].querySelector('svg')).toBeNull();
  });

  it('the_check_follows_the_value_given_by_the_form', async () => {
    const metadata = withMeta({ alternatives: ALTERNATIVES });
    render(
      <LocaleProvider locale="it">
        <FieldChoices field="publisher" metadata={metadata as never} value="Einaudi" onPick={() => {}} />
      </LocaleProvider>,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Altre versioni (2)' }));
    const items = await screen.findAllByRole('menuitem');
    expect(items[0].querySelector('svg')).toBeNull();
    expect(items[2].querySelector('svg')).not.toBeNull();
  });

  it('the_used_author_keeps_its_check_after_add_author', async () => {
    const metadata = { ...withMeta({ authors: ['Umberto Eco'], alternatives: [{ field: 'authors', value: 'U. Eco', source: 'open-library' }] }) };
    render(
      <LocaleProvider locale="it">
        <FieldChoices field="authors" metadata={metadata as never} value={['Umberto Eco', '']} onPick={() => {}} />
      </LocaleProvider>,
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Altre versioni (1)' }));
    const items = await screen.findAllByRole('menuitem');
    expect(items[0].querySelector('svg')).not.toBeNull();
    expect(items[1].querySelector('svg')).toBeNull();
  });

  it('a_comma_inside_a_name_is_not_two_authors', async () => {
    const metadata = { ...withMeta({ authors: ['Eco', 'Umberto'], alternatives: [{ field: 'authors', value: 'Eco,Umberto', source: 'open-library' }] }) };
    render(
      <LocaleProvider locale="it">
        <FieldChoices field="authors" metadata={metadata as never} value={['Eco', 'Umberto']} onPick={() => {}} />
      </LocaleProvider>,
    );
    await userEvent.click(screen.getByRole('button', { name: 'Altre versioni (1)' }));
    const items = await screen.findAllByRole('menuitem');
    expect(items[0].querySelector('svg')).not.toBeNull();
    expect(items[1].querySelector('svg')).toBeNull();
  });

  it('the_versions_menu_gets_the_dialog_body_as_boundary', async () => {
    const metadata = withMeta({ alternatives: ALTERNATIVES });
    menuProps.length = 0;
    const { container } = render(
      <LocaleProvider locale="it">
        <div id="body">
          <div data-dialog-content>
            <FieldChoices field="publisher" metadata={metadata as never} onPick={() => {}} />
          </div>
        </div>
      </LocaleProvider>,
    );
    await screen.findByRole('button', { name: 'Altre versioni (2)' });
    expect(menuProps.at(-1)?.collisionBoundary).toBe(container.querySelector('#body'));
  });

  it('choosing_a_version_writes_the_field', async () => {
    await lookedUp(withMeta({ alternatives: ALTERNATIVES }));
    await userEvent.click(await screen.findByRole('button', { name: 'Altre versioni (2)' }));
    await userEvent.click(await screen.findByRole('menuitem', { name: /^Einaudi/ }));
    expect(screen.getByRole('textbox', { name: 'Editore' })).toHaveValue('Einaudi');
  });

  it('fields_without_alternatives_show_nothing', async () => {
    await lookedUp(withMeta({}));
    expect(screen.queryByRole('button', { name: /Altre versioni/ })).toBeNull();
    expect(screen.queryByText(/Suggerit/)).toBeNull();
  });
});

describe('suggested tags', () => {
  it('suggested_subjects_become_tags_and_leave_the_list', async () => {
    await lookedUp(withMeta({ subjects: ['Medioevo', 'Gialli'] }));
    const group = await screen.findByRole('group', { name: 'Suggeriti:' });
    await userEvent.click(within(group).getByRole('button', { name: 'Medioevo' }));
    await waitFor(() => expect(within(screen.getByRole('list', { name: 'Tag scelti' })).getByText('Medioevo')).toBeInTheDocument());
    expect(within(group).queryByRole('button', { name: 'Medioevo' })).toBeNull();
    expect(within(group).getByRole('button', { name: 'Gialli' })).toBeInTheDocument();
  });

  it('suggested_tags_are_buttons_with_a_plus_and_a_border', async () => {
    await lookedUp(withMeta({ subjects: ['Medioevo'] }));
    const group = await screen.findByRole('group', { name: 'Suggeriti:' });
    const button = within(group).getByRole('button', { name: 'Medioevo' });
    expect(button.querySelector('svg')).not.toBeNull();
    const css = readFileSync(join(process.cwd(), 'src/modules/books/BookForm.module.css'), 'utf8');
    const rule = (sel: string) => css.match(new RegExp(`${sel.replace(/[.:()]/g, '\\$&')}\\s*\\{([^}]*)\\}`))?.[1] ?? '';
    const base = rule('.suggestedButton');
    expect(base).toMatch(/min-height:\s*24px/);
    expect(base).toMatch(/border:\s*1px solid var\(--bk-border-strong\)/);
    const hover = rule('.suggestedButton:hover:not(:disabled)');
    expect(hover).toMatch(/background:\s*var\(--bk-inset\)/);
    expect(hover).toMatch(/color:\s*var\(--bk-text-strong\)/);
  });

  it('at_most_five_suggested_tags', async () => {
    await lookedUp(withMeta({ subjects: ['a1', 'b2', 'c3', 'd4', 'e5', 'f6', 'g7'] }));
    const group = await screen.findByRole('group', { name: 'Suggeriti:' });
    expect(within(group).getAllByRole('button')).toHaveLength(5);
  });
});

describe('suggested genre', () => {
  it('dewey_823_suggests_narrativa', () => {
    expect(deweyGenre('823.914')).toBe('books.lookup.dewey.narrativa');
  });

  it('dewey_741_suggests_fumetti', () => {
    expect(deweyGenre('741.5')).toBe('books.lookup.dewey.fumetti');
  });

  it('dewey_510_suggests_scienze', () => {
    expect(deweyGenre('510')).toBe('books.lookup.dewey.c5');
  });

  it('the_genre_suggestion_hides_once_the_genre_is_set', async () => {
    await lookedUp(withMeta({ genre: null, dewey: '823.914' }));
    await openGroup('Raccolta');
    await userEvent.click(await screen.findByRole('button', { name: 'Suggerito: Narrativa' }));
    expect(screen.getByRole('textbox', { name: 'Genere' })).toHaveValue('Narrativa');
    expect(screen.queryByRole('button', { name: /Suggerito:/ })).toBeNull();
  });
});
