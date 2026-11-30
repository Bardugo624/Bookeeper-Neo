import type { InviteRole, Person, Role } from '../../../bridge/types';

export const INVITE_DAYS_MIN = 1;
export const INVITE_DAYS_MAX = 30;
export const INVITE_DAYS_DEFAULT = 7;

const DAY = 24 * 60 * 60 * 1000;

/** The roles an actor can give: the owner all three, an admin members and guests (`may()` of the server). */
export function assignableRoles(actor: Role): InviteRole[] {
  if (actor === 'owner') return ['admin', 'member', 'guest'];
  if (actor === 'admin') return ['member', 'guest'];
  return [];
}

/** Whom the actor manages: the owner everyone but themselves, an admin members and guests, nobody else. */
export function manages(actor: Role, person: Person): boolean {
  if (actor === 'owner') return !person.isMe && person.role !== 'owner';
  if (actor === 'admin') return person.role === 'member' || person.role === 'guest';
  return false;
}

/** The entries of a person's menu; the server decides anyway, but what the account can't do doesn't show. */
export function menuFor(actor: Role, person: Person): Array<'changeRole' | 'makeOwner' | 'remove'> {
  if (!manages(actor, person)) return [];
  return actor === 'owner' ? ['changeRole', 'makeOwner', 'remove'] : ['changeRole', 'remove'];
}

export function initials(name: string): string {
  const letters = name
    .trim()
    .split(/\s+/)
    .filter(Boolean)
    .map((w) => Array.from(w)[0]!);
  const picked = letters.length > 1 ? [letters[0]!, letters[letters.length - 1]!] : letters.slice(0, 2);
  return picked.join('').toLocaleUpperCase();
}

/** Whole days from `now` to `iso`, rounded up: an invite that expires in 4.2 days says 5. */
export function daysLeft(iso: string, now: number): number {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return 0;
  return Math.max(0, Math.ceil((ms - now) / DAY));
}

/** How long ago, as a unit and a count: today, days (under 2 weeks), weeks (under 2 months), months. */
export function seenAgo(iso: string, now: number): { unit: 'today' | 'days' | 'weeks' | 'months'; count: number } {
  const ms = Date.parse(iso);
  const days = Number.isNaN(ms) ? 0 : Math.max(0, Math.floor((now - ms) / DAY));
  if (days < 1) return { unit: 'today', count: 0 };
  if (days < 14) return { unit: 'days', count: days };
  if (days < 60) return { unit: 'weeks', count: Math.floor(days / 7) };
  return { unit: 'months', count: Math.floor(days / 30) };
}
