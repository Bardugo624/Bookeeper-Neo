import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { open, save } from '@tauri-apps/plugin-dialog';
import { openUrl } from '@tauri-apps/plugin-opener';
import { asAdminError } from './errors';
import type { Bridge, ProgressEvent, StatusEvent, TechLine } from './types';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** One `invoke` per command; a `CmdError` rejection becomes an `AdminError`. */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (e) {
    throw asAdminError(e);
  }
}

export function tauriBridge(): Bridge {
  const win = () => getCurrentWindow();
  return {
    appInfo: () => call('app_info'),
    appUpdateCheck: (channel) => call('app_update_check', { channel }),
    appUpdateInstall: () => call('app_update_install'),
    openExternal: (url) => openUrl(url),
    async pickKeyFile() {
      const picked = await open({ directory: false, multiple: false });
      return typeof picked === 'string' ? picked : null;
    },
    async pickSavePath(defaultName) {
      return (await save({ defaultPath: defaultName })) ?? null;
    },
    copyText: (text) => navigator.clipboard.writeText(text),
    minimize: () => win().minimize(),
    toggleMaximize: () => win().toggleMaximize(),
    close: () => win().close(),
    isMaximized: () => win().isMaximized(),
    onResized: (handler) => win().onResized(() => handler()),

    serversList: () => call('servers_list'),
    serverCheck: (id) => call('server_check', { id }),
    serverRename: (id, name) => call('server_rename', { id, name }),
    serverSetChannel: (id, channel) => call('server_set_channel', { id, channel }),
    serverForget: (id) => call('server_forget', { id }),
    serverUninstall: (id, deleteData) => call('server_uninstall', { id, deleteData }),
    serverRestart: (id) => call('server_restart', { id }),
    dockerStart: () => call('docker_start'),
    localAddresses: () => call('local_addresses'),

    installStart: (place, name, vps) => call('install_start', { place, name, vps }),
    sshPublicKey: (id) => call('ssh_public_key', { id }),
    vpsConnect: (id, auth) => call('vps_connect', { id, auth }),
    vpsTrustHostKey: (id, fingerprint) => call('vps_trust_host_key', { id, fingerprint }),
    installChecks: (id) => call('install_checks', { id }),
    installDocker: (id) => call('install_docker', { id }),
    checkDomain: (id, domain) => call('check_domain', { id, domain }),
    installSetAddress: (id, address) => call('install_set_address', { id, address }),
    installRun: (id) => call('install_run', { id }),
    ownerInvite: (id, reissue) => call('owner_invite', { id, reissue }),
    installFinish: (id) => call('install_finish', { id }),
    installAbandon: (id) => call('install_abandon', { id }),
    adoptScan: (id) => call('adopt_scan', { id }),
    adoptConfirm: (id) => call('adopt_confirm', { id }),

    createOwner: (id, form) => call('create_owner', { id, form }),
    apiLibraries: (id, email, password) => call('api_libraries', { id, email, password }),
    apiLogin: (id, email, password, libraryId) => call('api_login', { id, email, password, libraryId }),
    apiPair: (id, code) => call('api_pair', { id, code }),
    apiLogout: (id) => call('api_logout', { id }),

    peopleList: (id) => call('people_list', { id }),
    invitesList: (id) => call('invites_list', { id }),
    inviteCreate: (id, role, expiresInDays) => call('invite_create', { id, role, expiresInDays }),
    inviteRevoke: (id, inviteId) => call('invite_revoke', { id, inviteId }),
    personSetRole: (id, userId, role) => call('person_set_role', { id, userId, role }),
    personRemove: (id, userId) => call('person_remove', { id, userId }),
    personMakeOwner: (id, userId) => call('person_make_owner', { id, userId }),

    releaseInfo: (id) => call('release_info', { id }),
    updateRun: (id, version) => call('update_run', { id, version }),
    rollbackRetry: (id) => call('rollback_retry', { id }),
    updateHistory: (id) => call('update_history', { id }),

    googleKeyInfo: (id) => call('google_key_info', { id }),
    googleKeySave: (id, key, force) => call('google_key_save', { id, key, force }),
    googleKeyRemove: (id) => call('google_key_remove', { id }),
    sourceStats: (id) => call('source_stats', { id }),

    tlsInfo: (id) => call('tls_info', { id }),
    caddyRestart: (id) => call('caddy_restart', { id }),
    domainChange: (id, domain, email) => call('domain_change', { id, domain, email }),

    accessInfo: (id) => call('access_info', { id }),
    sshRotateKey: (id) => call('ssh_rotate_key', { id }),
    sshReinstallKey: (id, password) => call('ssh_reinstall_key', { id, password }),
    sshUseKeyFile: (id, path, passphrase) => call('ssh_use_key_file', { id, path, passphrase }),

    logsFetch: (id) => call('logs_fetch', { id }),
    logsSave: (id, path) => call('logs_save', { id, path }),

    onProgress: (handler) => listen<ProgressEvent>('admin://progress', (e) => handler(e.payload)),
    onTech: (handler) => listen<TechLine>('admin://tech', (e) => handler(e.payload)),
    onStatus: (handler) => listen<StatusEvent>('admin://status', (e) => handler(e.payload)),
  };
}
