import type { ServerId } from '../bridge/types';
import type { AddressDraft } from './ChecksStep';

const key = (id: ServerId) => `bk-admin-address-draft:${id}`;

/** What «Controlli» chose for «Indirizzo», kept until the address is saved: the installation can be closed in between. */
export function readAddressDraft(id: ServerId | undefined): AddressDraft {
  if (id === undefined) return {};
  try {
    const raw = JSON.parse(localStorage.getItem(key(id)) ?? '{}') as Record<string, unknown> | null;
    return {
      ...(typeof raw?.port === 'number' ? { port: raw.port } : {}),
      ...(raw?.external === true ? { external: true } : {}),
    };
  } catch {
    return {};
  }
}

/** An empty draft forgets the choice. */
export function writeAddressDraft(id: ServerId, draft: AddressDraft): void {
  try {
    if (Object.keys(draft).length === 0) localStorage.removeItem(key(id));
    else localStorage.setItem(key(id), JSON.stringify(draft));
  } catch {
    // Blocked storage: the choice lasts as long as the page.
  }
}
