// Synthetic data for the install scenarios and tests: Libreria Rossi, 203.0.113.24, libri.famigliarossi.it.
import { emptyMockData, type MockData } from '../bridge/mock';
import type { InstallStep, ServerSummary, StatusSnapshot, Vps } from '../bridge/types';

/** `emptyMockData`, called when a scenario is opened: not while the modules load. */
export function emptyData(): MockData {
  return emptyMockData();
}

export const VPS: Vps = { host: '203.0.113.24', port: 22, user: 'root' };
export const DOMAIN = 'libri.famigliarossi.it';
export const SETUP_LINK = `https://${DOMAIN}/#/setup?code=KQ7M-2PXD-9TRH`;

export function allGood(version: string): StatusSnapshot {
  return {
    checkedAt: '2026-11-30T09:00:00Z',
    tone: 'ok',
    headline: { key: 'allGood', params: {} },
    problems: [],
    facts: {
      version,
      address: null,
      httpsUntil: '2027-02-28T10:00:00Z',
      diskFreeBytes: 38e9,
      diskTotalBytes: 80e9,
      google: 'none',
      runningSince: '2026-11-30T08:55:00Z',
      people: 0,
      pendingInvites: 1,
      ssh: 'thisKey',
      lastAnswer: '2026-11-30T09:00:00Z',
    },
    update: null,
  };
}

/** A server whose installation stands at `step`: the steps before it are done. */
export function halfInstalled(
  over: Partial<ServerSummary> & Pick<ServerSummary, 'id' | 'name' | 'place'>,
  order: InstallStep[],
  step: InstallStep,
): ServerSummary {
  return {
    vps: null,
    origin: 'installed',
    address: null,
    publicUrl: null,
    channel: 'stable',
    status: null,
    account: null,
    journal: [],
    ...over,
    install: { step, done: order.slice(0, Math.max(0, order.indexOf(step))), updatedAt: '2026-11-30T09:00:00Z' },
  };
}

export const VPS_ORDER: InstallStep[] = ['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done'];
export const LOCAL_ORDER: InstallStep[] = ['where', 'checks', 'address', 'install', 'invite', 'sources', 'done'];

/** The data of a VPS server at `step`, with the answers every VPS screen of the sketches needs. */
export function vpsData(step: InstallStep, over: Partial<ServerSummary> = {}): MockData {
  const data = emptyData();
  data.servers = [
    halfInstalled(
      { id: 'vps-1', name: 'Libreria Rossi', place: 'vps', vps: VPS, address: { kind: 'caddy', domain: DOMAIN, email: null }, ...over },
      VPS_ORDER,
      step,
    ),
  ];
  data.newServerId = 'vps-1';
  data.ownerInvite = { url: SETUP_LINK, code: 'KQ7M-2PXD-9TRH' };
  data.release = { current: null, latest: { version: '2.5.1', pubDate: '2026-11-28T00:00:00Z', notes: '' }, channel: 'stable' };
  data.domainCheck = { domain: DOMAIN, addresses: [VPS.host], pointsHere: true, port80: 'free', port443: 'free', busyBy: null };
  return data;
}
