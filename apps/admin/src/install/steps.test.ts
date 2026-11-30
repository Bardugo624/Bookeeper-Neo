import { describe, expect, it } from 'vitest';
import { canGoBack, connectSteps, installSteps, nextOf, previousOf, resumeStep } from './steps';

describe('the steps', () => {
  it('are seven at home, from Dove to Fatto', () => {
    expect(installSteps('local')).toEqual(['where', 'checks', 'address', 'install', 'invite', 'sources', 'done']);
  });

  it('are eight on a VPS, with Accesso after Dove', () => {
    expect(installSteps('vps')).toEqual(['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done']);
  });

  it('go back only until the installation', () => {
    expect(['where', 'access', 'checks', 'address', 'install', 'invite', 'sources', 'done'].map((s) => canGoBack(s as never))).toEqual([
      false,
      true,
      true,
      true,
      false,
      false,
      false,
      false,
    ]);
  });

  it('move along their order and stop at the ends', () => {
    const order = installSteps('vps');
    expect(nextOf(order, 'where')).toBe('access');
    expect(nextOf(order, 'done')).toBe('done');
    expect(previousOf(order, 'checks')).toBe('access');
    expect(previousOf(order, 'where')).toBeNull();
  });

  it('resume at the saved step, never at Dove once the server exists', () => {
    expect(resumeStep('local', 'address')).toBe('address');
    expect(resumeStep('local', 'where')).toBe('checks');
    expect(resumeStep('vps', 'where')).toBe('access');
    // A local server has no «Accesso».
    expect(resumeStep('local', 'access')).toBe('checks');
    expect(resumeStep('vps', null)).toBe('where');
  });

  it('are four when connecting a VPS and three at home', () => {
    expect(connectSteps('vps')).toEqual(['where', 'access', 'found', 'done']);
    expect(connectSteps('local')).toEqual(['where', 'found', 'done']);
  });
});
