import type { CmdError, ErrorCode } from './types';

/** A rejected bridge call: the code picks the sentence; `detail` is technical text for «Dettagli tecnici». */
export class AdminError extends Error {
  code: ErrorCode;
  detail: string | null;

  constructor(code: ErrorCode, detail: string | null = null) {
    super(code);
    this.name = 'AdminError';
    this.code = code;
    this.detail = detail;
  }
}

function isCmdError(e: unknown): e is CmdError {
  return typeof e === 'object' && e !== null && typeof (e as { code?: unknown }).code === 'string';
}

/** Whatever a call rejected with, as an `AdminError`. Unknown shapes become `io`. */
export function asAdminError(e: unknown): AdminError {
  if (e instanceof AdminError) return e;
  if (isCmdError(e)) {
    const detail = (e as { detail?: unknown }).detail;
    return new AdminError(e.code, typeof detail === 'string' ? detail : null);
  }
  return new AdminError('io', e instanceof Error ? e.message : typeof e === 'string' ? e : null);
}
