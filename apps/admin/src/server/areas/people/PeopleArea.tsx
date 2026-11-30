import { useCallback, useEffect, useState } from 'react';
import { Button, IconButton, Tag } from '@bookeeper/ui/base';
import { Dialog, Menu, type MenuEntry } from '@bookeeper/ui/overlays';
import { asAdminError, useBridge, type Invite, type InviteRole, type Person, type Role } from '../../../bridge';
import { PageTitle, Panel, SectionTitle } from '../../../kit';
import { useNow } from '../../../list/useNow';
import { useLocale, useT, type Translate } from '../../../shell/i18n';
import { MailGlyph, UserPlusGlyph } from './glyphs';
import { InviteDialog } from './InviteDialog';
import { assignableRoles, daysLeft, initials, menuFor, seenAgo } from './model';
import { OwnerInviteCard } from './OwnerInviteCard';
import styles from './PeopleArea.module.css';
import { SignIn } from './SignIn';
import { useCurrentServer } from './useServer';

type Pending =
  | { kind: 'revoke'; invite: Invite }
  | { kind: 'owner'; person: Person }
  | { kind: 'remove'; person: Person }
  | { kind: 'role'; person: Person };

/** The plural messages of the people area: named by a variable, since the key test reads literal keys only. */
const plural = (t: Translate, name: string, count: number, vars: Record<string, string | number> = {}) =>
  t(`apeople.people.${name}`, { ...vars, count });

function seenText(t: Translate, locale: string, iso: string | null, now: number): string {
  if (!iso) return t('apeople.people.never');
  const { unit, count } = seenAgo(iso, now);
  // «oggi», «ieri», «3 giorni fa»: the words of the language, not a count in a template.
  const rtf = new Intl.RelativeTimeFormat(locale, { numeric: 'auto' });
  if (unit === 'today') return rtf.format(0, 'day');
  return rtf.format(-count, unit === 'days' ? 'day' : unit === 'weeks' ? 'week' : 'month');
}

/** Persone e inviti: the people of the library and its pending invites, or the way to sign in to see them. */
export function PeopleArea() {
  const t = useT();
  const { id, server } = useCurrentServer();
  const account = server?.account ?? null;
  // The session expired: back to the sign-in, with the sentence, even though the server still remembers an account.
  const [expired, setExpired] = useState(false);

  if (!server) return <PageTitle title={t('admin.views.people')} />;

  if (!account || expired) {
    return (
      <section className={styles.page}>
        <PageTitle title={t('apeople.people.title')} />
        <div className={styles.stack}>
          {!account ? <OwnerInviteCard id={id} /> : null}
          <SignIn id={id} notice={expired ? t('admin.errors.api_session_expired') : null} onSignedIn={() => setExpired(false)} />
        </div>
      </section>
    );
  }

  return <PeopleBody id={id} name={account.displayName} role={account.role} onExpired={() => setExpired(true)} />;
}

function PeopleBody({ id, name, role, onExpired }: { id: string; name: string; role: Role; onExpired(): void }) {
  const t = useT();
  const locale = useLocale();
  const bridge = useBridge();
  const now = useNow(60_000);
  const [people, setPeople] = useState<Person[] | null>(null);
  const [invites, setInvites] = useState<Invite[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [pending, setPending] = useState<Pending | null>(null);
  const [inviting, setInviting] = useState(false);
  const [busy, setBusy] = useState(false);
  const [newRole, setNewRole] = useState<InviteRole>('member');

  /** A failed call: an expired session goes back to the sign-in, the rest is said. */
  const fail = useCallback(
    (e: unknown) => {
      const code = asAdminError(e).code;
      if (code === 'api_session_expired') onExpired();
      else setError(t(`admin.errors.${code}`));
    },
    [onExpired, t],
  );

  const load = useCallback(async () => {
    try {
      const [p, i] = await Promise.all([bridge.peopleList(id), bridge.invitesList(id)]);
      setPeople(p);
      setInvites(i);
      setError(null);
    } catch (e) {
      fail(e);
    }
  }, [bridge, id, fail]);

  useEffect(() => {
    void load();
  }, [load]);

  async function confirm(call: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await call();
      setPending(null);
      await load();
    } catch (e) {
      setPending(null);
      fail(e);
    } finally {
      setBusy(false);
    }
  }

  const open = (p: Pending) => {
    if (p.kind === 'role') setNewRole(assignableRoles(role).find((r) => r === p.person.role) ?? assignableRoles(role)[0] ?? 'member');
    setPending(p);
  };

  const menuItems = (person: Person): MenuEntry[] =>
    menuFor(role, person).map((entry) => {
      if (entry === 'changeRole') return { id: entry, label: t('apeople.people.changeRole'), icon: 'pencil', onSelect: () => open({ kind: 'role', person }) };
      if (entry === 'makeOwner') return { id: entry, label: t('apeople.people.makeOwner'), icon: 'user', onSelect: () => open({ kind: 'owner', person }) };
      return { id: entry, label: t('apeople.people.remove'), icon: 'logout', danger: true, onSelect: () => open({ kind: 'remove', person }) };
    });

  const subtitle = people
    ? [
        plural(t, 'subtitle.people', people.length),
        ...(invites.length > 0 ? [plural(t, 'subtitle.invites', invites.length)] : []),
      ].join(' · ')
    : undefined;

  const close = (open: boolean) => !open && !busy && setPending(null);
  const dialog = { open: pending !== null, onOpenChange: close, closeLabel: t('admin.common.close') };
  const cancel = (
    <Button variant="ghost" onClick={() => setPending(null)}>
      {t('apeople.people.cancel')}
    </Button>
  );

  return (
    <section className={styles.page}>
      <PageTitle
        title={t('apeople.people.title')}
        subtitle={subtitle}
        actions={
          <Button variant="primary" onClick={() => setInviting(true)}>
            <UserPlusGlyph />
            {t('apeople.people.invite')}
          </Button>
        }
      />

      {error ? (
        <p className={styles.error} role="alert">
          {error}
        </p>
      ) : null}

      {people === null ? (
        error ? null : <p className={styles.quiet}>{t('apeople.people.loading')}</p>
      ) : (
        <>
          {invites.length > 0 ? (
            <section className={styles.group}>
              <SectionTitle>{t('apeople.people.pending')}</SectionTitle>
              <Panel as="div" className={styles.list}>
                <ul className={styles.rows}>
                  {invites.map((invite) => {
                    const left = daysLeft(invite.expiresAt, now);
                    const meta =
                      left === 0
                        ? t('apeople.people.inviteExpiresToday', { name: invite.createdBy })
                        : plural(t, 'inviteMeta', left, { name: invite.createdBy });
                    return (
                      <li key={invite.id} className={styles.row}>
                        <span className={styles.envelope}>
                          <MailGlyph />
                        </span>
                        <span className={styles.who}>
                          <span className={styles.name}>{t('apeople.people.inviteRow', { role: t(`admin.roles.${invite.role}`) })}</span>
                          <span className={styles.meta}>{meta}</span>
                        </span>
                        <Button variant="ghost" size="sm" onClick={() => open({ kind: 'revoke', invite })}>
                          {t('apeople.people.revoke')}
                        </Button>
                      </li>
                    );
                  })}
                </ul>
              </Panel>
            </section>
          ) : null}

          <section className={styles.group}>
            <SectionTitle>{t('apeople.people.peopleTitle')}</SectionTitle>
            <Panel as="div" className={styles.list}>
              <ul className={styles.rows}>
                {people.map((person) => {
                  const items = menuItems(person);
                  const sub = person.isMe
                    ? person.email
                      ? t('apeople.people.youEmail', { email: person.email })
                      : t('apeople.people.you')
                    : (person.email ?? plural(t, 'devices', person.devices));
                  return (
                    <li key={person.id} className={styles.row}>
                      <span className={styles.initials} aria-hidden="true">
                        {initials(person.displayName)}
                      </span>
                      <span className={styles.who}>
                        <span className={styles.name}>{person.displayName}</span>
                        <span className={styles.meta}>{sub}</span>
                      </span>
                      <Tag tone={person.role === 'owner' ? 'primary' : 'neutral'} data-role={person.role}>
                        {t(`admin.roles.${person.role}`)}
                      </Tag>
                      <span className={styles.seen}>{seenText(t, locale, person.lastSeen, now)}</span>
                      <span className={styles.menu}>
                        {items.length > 0 ? (
                          <Menu
                            trigger={<IconButton icon="more" label={t('apeople.people.menu', { name: person.displayName })} size="sm" />}
                            items={items}
                          />
                        ) : null}
                      </span>
                    </li>
                  );
                })}
              </ul>
            </Panel>
            <p className={styles.quiet}>
              {t('apeople.people.signedInAs', { name, role: t(`admin.roles.${role}`).toLocaleLowerCase(locale) })}
            </p>
          </section>
        </>
      )}

      {inviting ? (
        <InviteDialog
          id={id}
          actor={role}
          onClose={() => {
            setInviting(false);
            void load();
          }}
          onExpired={() => {
            setInviting(false);
            onExpired();
          }}
        />
      ) : null}

      {pending?.kind === 'revoke' ? (
        <Dialog
          {...dialog}
          tone="danger"
          title={t('apeople.people.revokeTitle')}
          description={t('apeople.people.revokeText', { role: t(`admin.roles.${pending.invite.role}`).toLocaleLowerCase(locale) })}
          footer={
            <>
              {cancel}
              <Button variant="danger" loading={busy} loadingLabel={t('apeople.people.revokeConfirm')} onClick={() => void confirm(() => bridge.inviteRevoke(id, pending.invite.id))}>
                {t('apeople.people.revokeConfirm')}
              </Button>
            </>
          }
        />
      ) : null}

      {pending?.kind === 'owner' ? (
        <Dialog
          {...dialog}
          tone="danger"
          title={t('apeople.people.makeOwnerTitle', { name: pending.person.displayName })}
          description={t('apeople.people.makeOwnerText', { name: pending.person.displayName })}
          footer={
            <>
              {cancel}
              <Button variant="danger" loading={busy} loadingLabel={t('apeople.people.makeOwner')} onClick={() => void confirm(() => bridge.personMakeOwner(id, pending.person.id))}>
                {t('apeople.people.makeOwner')}
              </Button>
            </>
          }
        />
      ) : null}

      {pending?.kind === 'remove' ? (
        <Dialog
          {...dialog}
          tone="danger"
          title={t('apeople.people.removeTitle', { name: pending.person.displayName })}
          description={t('apeople.people.removeText', { name: pending.person.displayName })}
          footer={
            <>
              {cancel}
              <Button variant="danger" loading={busy} loadingLabel={t('apeople.people.removeConfirm')} onClick={() => void confirm(() => bridge.personRemove(id, pending.person.id))}>
                {t('apeople.people.removeConfirm')}
              </Button>
            </>
          }
        />
      ) : null}

      {pending?.kind === 'role' ? (
        <Dialog
          {...dialog}
          title={t('apeople.people.changeRoleTitle', { name: pending.person.displayName })}
          footer={
            <>
              {cancel}
              <Button variant="primary" loading={busy} loadingLabel={t('apeople.people.changeRoleSave')} onClick={() => void confirm(() => bridge.personSetRole(id, pending.person.id, newRole))}>
                {t('apeople.people.changeRoleSave')}
              </Button>
            </>
          }
        >
          <fieldset className={styles.roles}>
            <legend className={styles.srOnly}>{t('apeople.people.changeRole')}</legend>
            {assignableRoles(role).map((r) => (
              <label key={r} className={styles.choice}>
                <input type="radio" name="new-role" value={r} checked={newRole === r} onChange={() => setNewRole(r)} />
                {t(`admin.roles.${r}`)}
              </label>
            ))}
          </fieldset>
        </Dialog>
      ) : null}
    </section>
  );
}
