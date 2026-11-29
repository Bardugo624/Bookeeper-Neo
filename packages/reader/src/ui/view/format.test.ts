import { describe, expect, it } from 'vitest';
import it_ from '../../../../i18n/src/locales/it/reader.json';
import { formatPercent, percentOf, percentPhrase, percentText } from './format';

const t = (key: string, vars?: Record<string, string | number>) => {
  const [, group, name] = key.split('.');
  return ((it_ as unknown as Record<string, Record<string, string>>)[group!]![name!] as string).replace('{percent}', String(vars?.percent));
};

describe('format', () => {
  it('last_page_reads_100', () => {
    expect(formatPercent(0.97, 'it', true)).toBe('100%');
    expect(formatPercent(1, 'en', true)).toBe('100%');
    expect(percentOf(0.97, true)).toBe(100);
  });

  it('before_the_end_never_100', () => {
    for (const f of [0.995, 0.9999, 1]) {
      expect(formatPercent(f)).toBe('99%');
      expect(percentOf(f)).toBe(99);
    }
  });

  it('the_article_follows_the_number', () => {
    const cases: [number, string][] = [
      [0, 'allo 0%'], [0.4, 'allo 0,4%'], [1, "all'1%"], [1.5, "all'1,5%"], [8, "all'8%"], [11, "all'11%"], [18, 'al 18%'],
      [45, 'al 45%'], [80, "all'80%"], [83, "all'83%"], [89, "all'89%"], [90, 'al 90%'], [100, 'al 100%'],
    ];
    for (const [p, want] of cases) expect(percentPhrase(t, 'reader.bottom.jump_back', p)).toBe(`Torna ${want}`);
    expect(percentPhrase(t, 'reader.resume.go', 0)).toBe('Vai allo 0%');
  });

  it('the_percent_stays_below_100_until_the_end', () => {
    expect(formatPercent(0.996)).toBe('99%');
    expect(formatPercent(0.9999)).toBe('99%');
    expect(percentOf(0.996)).toBe(99);
    expect(percentText(99.7)).toBe('99%');
  });
});
