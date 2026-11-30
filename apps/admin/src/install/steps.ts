import type { InstallStep, Place } from '../bridge/types';

/** The steps of «Aggiungi un server»: at home there is no «Accesso». */
export function installSteps(place: Place): InstallStep[] {
  return place === 'vps'
    ? ['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done']
    : ['where', 'checks', 'address', 'install', 'invite', 'sources', 'done'];
}

/** The steps of «Collega un server». */
export type ConnectStep = 'where' | 'access' | 'found' | 'done';

export function connectSteps(place: Place): ConnectStep[] {
  return place === 'vps' ? ['where', 'access', 'found', 'done'] : ['where', 'found', 'done'];
}

export function nextOf<S extends string>(order: S[], step: S): S {
  const i = order.indexOf(step);
  return order[Math.min(order.length - 1, i + 1)] ?? step;
}

export function previousOf<S extends string>(order: S[], step: S): S | null {
  const i = order.indexOf(step);
  return i > 0 ? (order[i - 1] ?? null) : null;
}

/** «Indietro» works up to the installation; after it the way is only forward. */
export function canGoBack(step: InstallStep): boolean {
  return step === 'access' || step === 'checks' || step === 'address';
}

/** The step a saved record asks for. A record that exists has already left «Dove». */
export function resumeStep(place: Place, saved: InstallStep | null): InstallStep {
  const order = installSteps(place);
  if (saved === null) return 'where';
  const step = order.includes(saved) ? saved : 'checks';
  return step === 'where' ? nextOf(order, 'where') : step;
}
