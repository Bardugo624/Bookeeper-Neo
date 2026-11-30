import type { ProblemId, StatusSnapshot } from '../bridge/types';

/** The pages of a server, in the order of the sidebar (`settings` sits apart, at the bottom). */
export type Area = 'overview' | 'updates' | 'people' | 'keys' | 'domain' | 'access' | 'logs';

export const AREAS: readonly Area[] = ['overview', 'updates', 'people', 'keys', 'domain', 'access', 'logs'];

export interface Marks {
  /** The number on «Panoramica»: every problem of the status. */
  problems: number;
  /** The dot of an area: amber when one of its problems is there, accent when only a new version is. */
  dots: Partial<Record<Area, 'warn' | 'accent'>>;
}

/** The area where a problem is looked at; the ones without one (disk, VPS, Docker, a half install) only count. */
const PROBLEM_AREA: Partial<Record<ProblemId, Area>> = {
  certExpiring: 'domain',
  googleInvalid: 'keys',
  googleQuota: 'keys',
  keyRefused: 'access',
  hostKeyChanged: 'access',
  updateRolledBack: 'updates',
  rollbackFailed: 'updates',
  serverStopped: 'logs',
};

/** The signs of the sidebar items: the count on the overview and the dot of each area that asks for a look. */
export function marks(status: StatusSnapshot | null, update: { version: string } | null = status?.update ?? null): Marks {
  const dots: Marks['dots'] = {};
  for (const problem of status?.problems ?? []) {
    const area = PROBLEM_AREA[problem.id];
    if (area) dots[area] = 'warn';
  }
  // The green-ish dot of «Aggiornamenti» is for a new version with no trouble of its own.
  if (update && dots.updates === undefined) dots.updates = 'accent';
  return { problems: status?.problems.length ?? 0, dots };
}
