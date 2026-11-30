import { beforeEach, describe, expect, it, vi } from 'vitest';

const invoke = vi.fn();
vi.mock('@tauri-apps/api/core', () => ({ invoke: (...a: unknown[]) => invoke(...a) }));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
vi.mock('@tauri-apps/api/window', () => ({ getCurrentWindow: vi.fn() }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open: vi.fn(), save: vi.fn() }));
vi.mock('@tauri-apps/plugin-opener', () => ({ openUrl: vi.fn() }));

import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { AdminError } from './errors';
import { isTauri, tauriBridge } from './tauri';

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
});

describe('tauriBridge commands', () => {
  // [method, args, command, invoke args]: the names of CONTRATTO §3 in snake_case, the arguments in camelCase.
  const cases: [string, unknown[], string, Record<string, unknown> | undefined][] = [
    ['appInfo', [], 'app_info', undefined],
    ['appUpdateCheck', ['beta'], 'app_update_check', { channel: 'beta' }],
    ['appUpdateInstall', [], 'app_update_install', undefined],
    ['serversList', [], 'servers_list', undefined],
    ['serverCheck', ['s1'], 'server_check', { id: 's1' }],
    ['serverRename', ['s1', 'N'], 'server_rename', { id: 's1', name: 'N' }],
    ['serverSetChannel', ['s1', 'beta'], 'server_set_channel', { id: 's1', channel: 'beta' }],
    ['serverForget', ['s1'], 'server_forget', { id: 's1' }],
    ['serverUninstall', ['s1', true], 'server_uninstall', { id: 's1', deleteData: true }],
    ['serverRestart', ['s1'], 'server_restart', { id: 's1' }],
    ['dockerStart', [], 'docker_start', undefined],
    ['localAddresses', [], 'local_addresses', undefined],
    ['installStart', ['vps', 'N', null], 'install_start', { place: 'vps', name: 'N', vps: null }],
    ['sshPublicKey', ['s1'], 'ssh_public_key', { id: 's1' }],
    ['vpsConnect', ['s1', { kind: 'thisKey' }], 'vps_connect', { id: 's1', auth: { kind: 'thisKey' } }],
    ['vpsTrustHostKey', ['s1', 'F'], 'vps_trust_host_key', { id: 's1', fingerprint: 'F' }],
    ['installChecks', ['s1'], 'install_checks', { id: 's1' }],
    ['installDocker', ['s1'], 'install_docker', { id: 's1' }],
    ['checkDomain', ['s1', 'd.it'], 'check_domain', { id: 's1', domain: 'd.it' }],
    ['installSetAddress', ['s1', { kind: 'home', lanIp: 'x', port: 1 }], 'install_set_address', { id: 's1', address: { kind: 'home', lanIp: 'x', port: 1 } }],
    ['installRun', ['s1'], 'install_run', { id: 's1' }],
    ['ownerInvite', ['s1', true], 'owner_invite', { id: 's1', reissue: true }],
    ['installFinish', ['s1'], 'install_finish', { id: 's1' }],
    ['installAbandon', ['s1'], 'install_abandon', { id: 's1' }],
    ['adoptScan', ['s1'], 'adopt_scan', { id: 's1' }],
    ['adoptConfirm', ['s1'], 'adopt_confirm', { id: 's1' }],
    ['createOwner', ['s1', { a: 1 }], 'create_owner', { id: 's1', form: { a: 1 } }],
    ['apiLibraries', ['s1', 'e', 'p'], 'api_libraries', { id: 's1', email: 'e', password: 'p' }],
    ['apiLogin', ['s1', 'e', 'p', 'l1'], 'api_login', { id: 's1', email: 'e', password: 'p', libraryId: 'l1' }],
    ['apiPair', ['s1', 'C'], 'api_pair', { id: 's1', code: 'C' }],
    ['apiLogout', ['s1'], 'api_logout', { id: 's1' }],
    ['peopleList', ['s1'], 'people_list', { id: 's1' }],
    ['invitesList', ['s1'], 'invites_list', { id: 's1' }],
    ['inviteCreate', ['s1', 'guest', 7], 'invite_create', { id: 's1', role: 'guest', expiresInDays: 7 }],
    ['inviteRevoke', ['s1', 'i1'], 'invite_revoke', { id: 's1', inviteId: 'i1' }],
    ['personSetRole', ['s1', 'u1', 'admin'], 'person_set_role', { id: 's1', userId: 'u1', role: 'admin' }],
    ['personRemove', ['s1', 'u1'], 'person_remove', { id: 's1', userId: 'u1' }],
    ['personMakeOwner', ['s1', 'u1'], 'person_make_owner', { id: 's1', userId: 'u1' }],
    ['releaseInfo', ['s1'], 'release_info', { id: 's1' }],
    ['updateRun', ['s1', '2.5.1'], 'update_run', { id: 's1', version: '2.5.1' }],
    ['rollbackRetry', ['s1'], 'rollback_retry', { id: 's1' }],
    ['updateHistory', ['s1'], 'update_history', { id: 's1' }],
    ['googleKeyInfo', ['s1'], 'google_key_info', { id: 's1' }],
    ['googleKeySave', ['s1', 'k', false], 'google_key_save', { id: 's1', key: 'k', force: false }],
    ['googleKeyRemove', ['s1'], 'google_key_remove', { id: 's1' }],
    ['sourceStats', ['s1'], 'source_stats', { id: 's1' }],
    ['tlsInfo', ['s1'], 'tls_info', { id: 's1' }],
    ['caddyRestart', ['s1'], 'caddy_restart', { id: 's1' }],
    ['domainChange', ['s1', 'd.it', null], 'domain_change', { id: 's1', domain: 'd.it', email: null }],
    ['accessInfo', ['s1'], 'access_info', { id: 's1' }],
    ['sshRotateKey', ['s1'], 'ssh_rotate_key', { id: 's1' }],
    ['sshReinstallKey', ['s1', 'p'], 'ssh_reinstall_key', { id: 's1', password: 'p' }],
    ['sshUseKeyFile', ['s1', '/k', null], 'ssh_use_key_file', { id: 's1', path: '/k', passphrase: null }],
    ['logsFetch', ['s1'], 'logs_fetch', { id: 's1' }],
    ['logsSave', ['s1', '/l'], 'logs_save', { id: 's1', path: '/l' }],
  ];

  it.each(cases)('%s calls %s', async (method, args, command, invokeArgs) => {
    const bridge = tauriBridge() as unknown as Record<string, (...a: unknown[]) => Promise<unknown>>;
    await bridge[method]!(...args);
    expect(invoke).toHaveBeenCalledTimes(1);
    expect(invoke).toHaveBeenCalledWith(command, invokeArgs);
  });

  it('turns a CmdError rejection into an AdminError', async () => {
    invoke.mockRejectedValue({ code: 'busy', detail: 'x' });
    const error = await tauriBridge().serverRestart('s1').catch((e: unknown) => e);
    expect(error).toBeInstanceOf(AdminError);
    expect(error).toMatchObject({ code: 'busy', detail: 'x' });
  });

  it('listens to the three events of CONTRATTO §4', async () => {
    const bridge = tauriBridge();
    vi.mocked(listen).mockResolvedValue(() => undefined);
    await bridge.onProgress(() => undefined);
    await bridge.onTech(() => undefined);
    await bridge.onStatus(() => undefined);
    expect(vi.mocked(listen).mock.calls.map((c) => c[0])).toEqual(['admin://progress', 'admin://tech', 'admin://status']);
  });

  it('hands the payload of an event to the handler', async () => {
    const handler = vi.fn();
    vi.mocked(listen).mockImplementation(async (_name, cb) => {
      (cb as (e: { payload: unknown }) => void)({ payload: { serverId: 's1' } });
      return () => undefined;
    });
    await tauriBridge().onStatus(handler);
    expect(handler).toHaveBeenCalledWith({ serverId: 's1' });
  });

  it('drives the window through the Tauri window', async () => {
    const win = { minimize: vi.fn(), toggleMaximize: vi.fn(), close: vi.fn(), isMaximized: vi.fn().mockResolvedValue(true) };
    vi.mocked(getCurrentWindow).mockReturnValue(win as never);
    const bridge = tauriBridge();
    await bridge.minimize();
    await bridge.toggleMaximize();
    await bridge.close();
    expect(await bridge.isMaximized()).toBe(true);
    expect(win.minimize).toHaveBeenCalled();
    expect(win.toggleMaximize).toHaveBeenCalled();
    expect(win.close).toHaveBeenCalled();
  });
});

describe('isTauri', () => {
  it('is false in a plain page', () => {
    expect(isTauri()).toBe(false);
  });
});
