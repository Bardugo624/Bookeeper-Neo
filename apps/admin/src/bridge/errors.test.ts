import { describe, expect, it } from 'vitest';
import { AdminError, asAdminError } from './errors';

describe('asAdminError', () => {
  it('keeps an AdminError', () => {
    const e = new AdminError('busy');
    expect(asAdminError(e)).toBe(e);
  });

  it('reads a CmdError', () => {
    const e = asAdminError({ code: 'command_failed', detail: 'exit 1' });
    expect(e).toBeInstanceOf(AdminError);
    expect(e.code).toBe('command_failed');
    expect(e.detail).toBe('exit 1');
    expect(asAdminError({ code: 'busy', detail: null }).detail).toBeNull();
  });

  it('turns anything else into io', () => {
    expect(asAdminError(new Error('boom')).code).toBe('io');
    expect(asAdminError('nope').detail).toBe('nope');
    expect(asAdminError(undefined).code).toBe('io');
  });
});
