import { describe, expect, it } from 'vitest';
import { parseSetupLink } from './setupLink';

describe('parseSetupLink', () => {
  it('parses_the_link', () => {
    const want = { address: 'https://libri.example', code: 'K7Q2-AB12-CD34' };
    expect(parseSetupLink('https://libri.example/#/setup?code=K7Q2-AB12-CD34')).toEqual(want);
    expect(parseSetupLink('https://libri.example#/setup?code=K7Q2-AB12-CD34')).toEqual(want);
  });

  it('accepts_a_port_and_spaces', () => {
    expect(parseSetupLink('  http://192.168.1.5:8080/#/setup?code=K7Q2-AB12-CD34\n')).toEqual({
      address: 'http://192.168.1.5:8080',
      code: 'K7Q2-AB12-CD34',
    });
  });

  it('rejects_other_links', () => {
    for (const text of [
      '',
      'libri.example',
      'https://libri.example',
      'https://libri.example/#/setup',
      'https://libri.example/#/setup?code=',
      'https://libri.example/#/pair?code=ABCD2345',
      'ftp://libri.example/#/setup?code=K7Q2-AB12-CD34',
      'https://libri.example/books#/setup?code=K7Q2-AB12-CD34',
    ])
      expect(parseSetupLink(text), text).toBeNull();
  });

  it('ignores_a_link_still_being_typed', () => {
    expect(parseSetupLink('https://libri.example/#/setup?code=K')).toBeNull();
    expect(parseSetupLink('https://libri.example/#/setup?code=K7Q2-AB12')).toBeNull();
  });
});
