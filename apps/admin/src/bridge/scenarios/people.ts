import { rossi } from '../../list/sample';
import { emptyMockData, type MockData, type Scenario } from '../mock';
import type { ServerSummary } from '../types';

const DAY = 24 * 60 * 60_000;
const ago = (days: number) => new Date(Date.now() - days * DAY).toISOString();
const inDays = (days: number) => new Date(Date.now() + days * DAY).toISOString();

const withAccount = (): ServerSummary => ({
  ...rossi(),
  account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
});

/** Sketch 10: signed in as the owner, one pending invite and four people. */
export const scenario: Scenario = {
  name: 'people',
  route: '/server/rossi/people',
  get data(): MockData {
    return {
      ...emptyMockData(),
      servers: [withAccount()],
      account: { displayName: 'Marta Rossi', role: 'owner', libraryName: 'Libreria Rossi' },
      people: [
        { id: 'u1', displayName: 'Marta Rossi', role: 'owner', isMe: true, email: 'marta@famigliarossi.it', devices: 3, lastSeen: new Date().toISOString() },
        { id: 'u2', displayName: 'Luca Rossi', role: 'admin', isMe: false, email: 'luca@famigliarossi.it', devices: 2, lastSeen: ago(1) },
        { id: 'u3', displayName: 'Giulia Rossi', role: 'member', isMe: false, email: null, devices: 2, lastSeen: ago(3) },
        { id: 'u4', displayName: 'Nonno Bruno', role: 'guest', isMe: false, email: null, devices: 1, lastSeen: ago(14) },
      ],
      invites: [{ id: 'i1', role: 'member', createdBy: 'Marta Rossi', createdAt: ago(2), expiresAt: inDays(4.5) }],
      createdInvite: {
        link: 'https://libri.famigliarossi.it/#/pair?code=K7QM-4TXD-9HWP',
        code: 'K7QM-4TXD-9HWP',
        role: 'member',
        expiresAt: inDays(7),
      },
    };
  },
};
