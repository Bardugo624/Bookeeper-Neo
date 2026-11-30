import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { ApiAccount, Invite, Person, Role } from '../../../bridge';
import type { MockData } from '../../../bridge/mock';
import { rossi } from '../../../list/sample';
import { renderRoutes } from '../../../shell/testing';
import { PeopleArea } from './PeopleArea';

const DAY = 24 * 60 * 60_000;
const ago = (d: number) => new Date(Date.now() - d * DAY).toISOString();

const account = (role: Role = 'owner'): ApiAccount => ({ displayName: 'Marta Rossi', role, libraryName: 'Libreria Rossi' });

const PEOPLE: Person[] = [
  { id: 'u1', displayName: 'Marta Rossi', role: 'owner', isMe: true, email: 'marta@famigliarossi.it', devices: 3, lastSeen: ago(0) },
  { id: 'u2', displayName: 'Luca Rossi', role: 'admin', isMe: false, email: 'luca@famigliarossi.it', devices: 2, lastSeen: ago(1) },
  { id: 'u3', displayName: 'Giulia Rossi', role: 'member', isMe: false, email: null, devices: 2, lastSeen: ago(3) },
  { id: 'u4', displayName: 'Nonno Bruno', role: 'guest', isMe: false, email: null, devices: 1, lastSeen: ago(14) },
];
const INVITES: Invite[] = [{ id: 'i1', role: 'member', createdBy: 'Marta Rossi', createdAt: ago(2), expiresAt: new Date(Date.now() + 4.5 * DAY).toISOString() }];

function data(over: Partial<MockData> & { me?: ApiAccount | null } = {}): Partial<MockData> {
  const { me = account(), ...rest } = over;
  return {
    servers: [{ ...rossi(), account: me }],
    account: me ?? account(),
    people: PEOPLE,
    invites: INVITES,
    createdInvite: { link: 'https://libri.famigliarossi.it/#/pair?code=K7QM-4TXD-9HWP', code: 'K7QM-4TXD-9HWP', role: 'member', expiresAt: new Date(Date.now() + 7 * DAY).toISOString() },
    ...rest,
  };
}

const routes = [{ path: '/server/:id/people', element: <PeopleArea /> }];
const render = (d: Partial<MockData>) => renderRoutes(routes, '/server/rossi/people', { data: d });
const called = (h: { bridge: { calls: Array<{ method: string; args: unknown[] }> } }, method: string) => h.bridge.calls.filter((c) => c.method === method);

async function openMenu(name: string) {
  await userEvent.click(await screen.findByRole('button', { name: `Altro su ${name}` }));
}

describe('PeopleArea', () => {
  it('without_account_asks_to_sign_in', async () => {
    render(data({ me: null }));
    expect(await screen.findByRole('heading', { name: 'Per vedere le persone entra con il tuo account' })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'Accedi' })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: 'Usa un codice di collegamento' })).toBeInTheDocument();
  });

  it('says why a sign-in failed, under the form', async () => {
    const h = render(data({ me: null, libraries: [{ id: 'l1', name: 'Libreria Rossi' }], errors: { apiLibraries: 'api_auth' } }));
    await userEvent.type(await screen.findByLabelText('Email'), 'marta@famigliarossi.it');
    await userEvent.type(screen.getByLabelText('Password'), 'sbagliata');
    await userEvent.click(screen.getByRole('button', { name: 'Continua' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Email o password sbagliate');
    expect(called(h, 'apiLogin')).toHaveLength(0);
  });

  it('login_with_two_libraries_asks_which', async () => {
    const libraries = [
      { id: 'l1', name: 'Libreria Rossi' },
      { id: 'l2', name: 'Biblioteca di Luca' },
    ];
    const h = render(data({ me: null, libraries }));
    await userEvent.type(await screen.findByLabelText('Email'), 'marta@famigliarossi.it');
    await userEvent.type(screen.getByLabelText('Password'), 'segreta');
    await userEvent.click(screen.getByRole('button', { name: 'Continua' }));
    expect(await screen.findByText('In quale libreria entri?')).toBeInTheDocument();
    expect(called(h, 'apiLogin')).toHaveLength(0);
    await userEvent.click(screen.getByRole('radio', { name: 'Biblioteca di Luca' }));
    await userEvent.click(screen.getByRole('button', { name: 'Accedi' }));
    await waitFor(() => expect(called(h, 'apiLogin')).toHaveLength(1));
    expect(called(h, 'apiLogin')[0]!.args).toEqual(['rossi', 'marta@famigliarossi.it', 'segreta', 'l2']);
    expect(await screen.findByRole('heading', { name: 'Persone', level: 2 })).toBeInTheDocument();
  });

  it('pairing_code_signs_in', async () => {
    const h = render(data({ me: null }));
    await userEvent.click(await screen.findByRole('tab', { name: 'Usa un codice di collegamento' }));
    expect(screen.getByText(/Impostazioni › Dispositivi/)).toBeInTheDocument();
    await userEvent.type(screen.getByLabelText('Codice di collegamento'), 'ABCD-1234');
    await userEvent.click(screen.getByRole('button', { name: 'Collega' }));
    await waitFor(() => expect(called(h, 'apiPair')).toHaveLength(1));
    expect(called(h, 'apiPair')[0]!.args).toEqual(['rossi', 'ABCD-1234']);
    expect(await screen.findByText('Luca Rossi')).toBeInTheDocument();
  });

  it('owner_invite_card_shows_only_before_setup', async () => {
    const owner = { url: 'https://libri.famigliarossi.it/#/setup?code=ABCD-EFGH-JKLM', code: 'ABCD-EFGH-JKLM' };
    const first = render(data({ me: null, ownerInvite: owner }));
    expect(await screen.findByRole('heading', { name: 'Il primo invito' })).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'Il codice QR del primo invito' })).toBeInTheDocument();
    expect(screen.getByText(owner.url)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Invia per email' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Fanne uno nuovo' }));
    await waitFor(() => expect(called(first, 'ownerInvite').map((c) => c.args[1])).toEqual([false, true]));
    first.unmount();

    // The library exists: the server says `setup_closed` and the card isn't there.
    const closed = render(data({ me: null, ownerInvite: owner, errors: { ownerInvite: 'setup_closed' } }));
    await screen.findByRole('heading', { name: 'Per vedere le persone entra con il tuo account' });
    await waitFor(() => expect(called(closed, 'ownerInvite')).toHaveLength(1));
    expect(screen.queryByRole('heading', { name: 'Il primo invito' })).not.toBeInTheDocument();
    closed.unmount();

    // With an account the first invite isn't asked for at all.
    const signed = render(data({ ownerInvite: owner }));
    await screen.findByText('Luca Rossi');
    expect(called(signed, 'ownerInvite')).toHaveLength(0);
  });

  it('lists the pending invite and the people, with who you are', async () => {
    render(data());
    expect(await screen.findByText('4 persone · un invito in attesa')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Persone e inviti', level: 1 })).toBeInTheDocument();
    expect(screen.getByText('Invito come Membro')).toBeInTheDocument();
    expect(screen.getByText('creato da Marta Rossi · scade fra 5 giorni')).toBeInTheDocument();
    expect(screen.getByText('Tu · marta@famigliarossi.it')).toBeInTheDocument();
    expect(screen.getByText('luca@famigliarossi.it')).toBeInTheDocument();
    expect(screen.getByText('2 dispositivi')).toBeInTheDocument();
    expect(screen.getByText('1 dispositivo')).toBeInTheDocument();
    expect(screen.getByText('Entri come Marta Rossi, proprietario. Bookeeper Admin è uno dei suoi dispositivi.')).toBeInTheDocument();
  });

  it('invite_dialog_offers_admin_only_to_the_owner', async () => {
    const owner = render(data());
    await userEvent.click(await screen.findByRole('button', { name: 'Invita qualcuno' }));
    let dialog = await screen.findByRole('dialog', { name: 'Invita qualcuno' });
    expect(within(dialog).getAllByRole('radio').map((r) => (r as HTMLInputElement).value)).toEqual(['admin', 'member', 'guest']);
    expect(within(dialog).getByRole('radio', { name: 'Membro' })).toBeChecked();
    expect(within(dialog).getByLabelText(/Durata/)).toHaveValue(7);
    owner.unmount();

    render(data({ me: account('admin') }));
    await userEvent.click(await screen.findByRole('button', { name: 'Invita qualcuno' }));
    dialog = await screen.findByRole('dialog', { name: 'Invita qualcuno' });
    expect(within(dialog).getAllByRole('radio').map((r) => (r as HTMLInputElement).value)).toEqual(['member', 'guest']);
  });

  it('a_created_invite_shows_link_qr_and_code_once', async () => {
    const h = render(data());
    await userEvent.click(await screen.findByRole('button', { name: 'Invita qualcuno' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Crea l’invito' }));
    const dialog = await screen.findByRole('dialog', { name: 'Invito come Membro' });
    expect(called(h, 'inviteCreate')[0]!.args).toEqual(['rossi', 'member', 7]);
    expect(within(dialog).getByRole('img', { name: 'Il codice QR dell’invito' })).toBeInTheDocument();
    expect(within(dialog).getByText('https://libri.famigliarossi.it/#/pair?code=K7QM-4TXD-9HWP')).toBeInTheDocument();
    expect(within(dialog).getByText('K7QM-4TXD-9HWP')).toBeInTheDocument();
    expect(within(dialog).getByText('Il link si vede solo adesso.')).toBeInTheDocument();
    await userEvent.click(within(dialog).getByRole('button', { name: 'Fatto' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    // The new invite is in the list, and the link is gone.
    expect(await screen.findByText('4 persone · 2 inviti in attesa')).toBeInTheDocument();
    expect(screen.queryByText('K7QM-4TXD-9HWP')).not.toBeInTheDocument();
  });

  it('revoke_asks_a_red_confirmation', async () => {
    const h = render(data());
    await userEvent.click(await screen.findByRole('button', { name: 'Ritira' }));
    const dialog = await screen.findByRole('dialog', { name: 'Ritirare l’invito?' });
    expect(dialog.className).toMatch(/danger/);
    expect(called(h, 'inviteRevoke')).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Ritira l’invito' }));
    await waitFor(() => expect(called(h, 'inviteRevoke')[0]?.args).toEqual(['rossi', 'i1']));
    await waitFor(() => expect(screen.queryByText('Invito come Membro')).not.toBeInTheDocument());
  });

  it('the_menu_follows_the_role_rules', async () => {
    // The owner: every other person has the three entries, themselves none.
    const owner = render(data());
    await screen.findByText('Luca Rossi');
    expect(screen.queryByRole('button', { name: 'Altro su Marta Rossi' })).not.toBeInTheDocument();
    await openMenu('Luca Rossi');
    expect(await screen.findByRole('menuitem', { name: 'Cambia ruolo' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: 'Rendi proprietario' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: 'Togli dalla libreria' })).toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    owner.unmount();

    // An admin: members and guests, without «Rendi proprietario»; not the owner, not another admin.
    const admin = render(data({ me: account('admin'), people: PEOPLE.map((p) => (p.id === 'u1' ? { ...p, isMe: false } : p.id === 'u2' ? { ...p, isMe: true } : p)) }));
    await screen.findByText('Giulia Rossi');
    expect(screen.queryByRole('button', { name: 'Altro su Marta Rossi' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Altro su Luca Rossi' })).not.toBeInTheDocument();
    await openMenu('Giulia Rossi');
    expect(await screen.findByRole('menuitem', { name: 'Cambia ruolo' })).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: 'Togli dalla libreria' })).toBeInTheDocument();
    expect(screen.queryByRole('menuitem', { name: 'Rendi proprietario' })).not.toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    admin.unmount();

    // A member sees no menu at all.
    render(data({ me: account('member') }));
    await screen.findByText('Giulia Rossi');
    expect(screen.queryByRole('button', { name: /^Altro su/ })).not.toBeInTheDocument();
  });

  it('changes a role in a dialog', async () => {
    const h = render(data());
    await openMenu('Giulia Rossi');
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Cambia ruolo' }));
    const dialog = await screen.findByRole('dialog', { name: 'Cambia il ruolo di Giulia Rossi' });
    expect(within(dialog).getByRole('radio', { name: 'Membro' })).toBeChecked();
    await userEvent.click(within(dialog).getByRole('radio', { name: 'Ospite' }));
    await userEvent.click(within(dialog).getByRole('button', { name: 'Salva' }));
    await waitFor(() => expect(called(h, 'personSetRole')[0]?.args).toEqual(['rossi', 'u3', 'guest']));
  });

  it('removing a person asks a red confirmation', async () => {
    const h = render(data());
    await openMenu('Nonno Bruno');
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Togli dalla libreria' }));
    const dialog = await screen.findByRole('dialog', { name: 'Togliere Nonno Bruno dalla libreria?' });
    expect(dialog.className).toMatch(/danger/);
    expect(called(h, 'personRemove')).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Togli dalla libreria' }));
    await waitFor(() => expect(called(h, 'personRemove')[0]?.args).toEqual(['rossi', 'u4']));
  });

  it('make_owner_asks_a_red_confirmation', async () => {
    const h = render(data());
    await openMenu('Luca Rossi');
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Rendi proprietario' }));
    const dialog = await screen.findByRole('dialog', { name: 'Rendere Luca Rossi proprietario?' });
    expect(dialog.className).toMatch(/danger/);
    expect(within(dialog).getByText(/Passi la libreria a Luca Rossi/)).toBeInTheDocument();
    expect(called(h, 'personMakeOwner')).toHaveLength(0);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Rendi proprietario' }));
    await waitFor(() => expect(called(h, 'personMakeOwner')[0]?.args).toEqual(['rossi', 'u2']));
  });

  it('says it when the server refuses an action', async () => {
    render(data({ errors: { personRemove: 'api_forbidden' } }));
    await openMenu('Nonno Bruno');
    await userEvent.click(await screen.findByRole('menuitem', { name: 'Togli dalla libreria' }));
    await userEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Togli dalla libreria' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Questo account non può farlo');
  });

  it('session_expired_goes_back_to_sign_in', async () => {
    render(data({ errors: { peopleList: 'api_session_expired' } }));
    expect(await screen.findByRole('heading', { name: 'Per vedere le persone entra con il tuo account' })).toBeInTheDocument();
    expect(screen.getByText('L’accesso è scaduto. Entra di nuovo con la password.')).toBeInTheDocument();
  });

  it('yesterday_reads_ieri', async () => {
    render(data());
    expect(await screen.findByText('ieri')).toBeInTheDocument();
    expect(screen.getByText('oggi')).toBeInTheDocument();
    expect(screen.queryByText('1 giorno fa')).not.toBeInTheDocument();
  });
});
