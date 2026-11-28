import { renderHook } from '@testing-library/react';
import type { ReactNode } from 'react';
import { describe, expect, it, vi } from 'vitest';
import type { Question } from '../ui/view';

const offer = { percent: 8, at: 1, target: { kind: 'cfi', value: 'x' }, source: { kind: 'position', deviceKind: 'mobile' } };
const page = { ...offer, source: { kind: 'page', page: 12 } };
let current: unknown = offer;

vi.mock('../model', () => ({ decideResume: () => current }));
vi.mock('@bookeeper/ui/overlays', () => ({ useToast: () => ({ show: vi.fn() }) }));
vi.mock('../i18n', async () => {
  const it = (await import('../../../i18n/src/locales/it/reader.json')).default as unknown as Record<string, Record<string, string>>;
  return {
    useReaderLocale: () => 'it',
    useReaderT: () => (key: string, vars?: Record<string, string | number>) => {
      const [, g, n] = key.split('.');
      return Object.entries(vars ?? {}).reduce((s, [k, v]) => s.replace(`{${k}}`, String(v)), it[g!]![n!]!);
    },
  };
});

import { useQuestion } from './useQuestion';

const run = () =>
  renderHook(() =>
    useQuestion({
      backend: { deviceId: 'd' } as never, opened: { toc: [] } as never, relocation: null, localAtOpen: null,
      sources: [{}] as never, reading: null, goTo: vi.fn(),
    }),
  ).result.current.question as Question;

describe('useQuestion', () => {
  it('go_and_the_detail_show_the_same_number', () => {
    current = { ...offer, percent: 0.4 };
    const q = run();
    expect(q.detail).toContain('0,4%');
    expect(q.actions.find((a) => a.id === 'go')!.label).toBe('Vai allo 0,4%');
    current = page;
    expect(run().text).toBe('Hai segnato pagina 12 (8%)');
  });

  it('go_reads_its_article', () => {
    current = offer;
    expect(run().actions.find((a) => a.id === 'go')!.label).toBe("Vai all'8%");
  });
});
