import { readFileSync } from 'node:fs';
import { fireEvent, render, screen } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { SourceList, type SourceItem, type SourceStatus } from './SourceList';

const make = (status: SourceStatus, label: string = status): SourceItem => ({ id: status, name: `N-${status}`, status, statusLabel: label });

it('each_status_has_its_dot_and_its_words', () => {
  const all: SourceStatus[] = ['found', 'empty', 'error', 'timeout', 'rate_limited', 'not_configured'];
  const { container } = render(<SourceList title="Fonti" sources={all.map((s) => make(s, `w-${s}`))} />);
  for (const s of all) {
    expect(screen.getByText(`w-${s}`)).toBeTruthy();
    const dot = container.querySelector(`[data-status="${s}"]`)!;
    expect(dot.getAttribute('aria-hidden')).toBe('true');
    const cls = dot.className;
    if (s === 'found') expect(cls).toMatch(/found/);
    else if (['error', 'timeout', 'rate_limited'].includes(s)) expect(cls).toMatch(/warn/);
    else expect(cls).toMatch(/hollow/);
  }
});

it('retry_shows_only_after_a_failure', () => {
  const onRetry = vi.fn();
  const props = { title: 'Fonti', retryLabel: 'Riprova', retryName: 'Riprova le fonti' };
  const { rerender } = render(<SourceList {...props} sources={[make('found'), make('empty')]} onRetry={onRetry} />);
  expect(screen.queryByRole('button')).toBeNull();
  rerender(<SourceList {...props} sources={[make('found'), make('timeout')]} />);
  expect(screen.queryByRole('button')).toBeNull();
  rerender(<SourceList {...props} sources={[make('found'), make('timeout')]} onRetry={onRetry} />);
  fireEvent.click(screen.getByRole('button', { name: 'Riprova le fonti' }));
  expect(onRetry).toHaveBeenCalledOnce();
});

it('rows_have_accessible_names', () => {
  render(
    <SourceList
      title="Fonti"
      sources={[{ id: 'google-books', name: 'Google Books', status: 'rate_limited', statusLabel: 'Limite raggiunto' }]}
    />,
  );
  expect(screen.getByRole('list')).toBeTruthy();
  expect(screen.getByRole('listitem', { name: 'Google Books: limite raggiunto' })).toBeTruthy();
});

it('pending_row_has_the_hollow_dot_and_its_label', () => {
  const { container } = render(<SourceList title="Fonti" sources={[make('pending', 'In attesa')]} />);
  expect(screen.getByText('In attesa')).toBeTruthy();
  const dot = container.querySelector('[data-status="pending"]')!;
  expect(dot.getAttribute('aria-hidden')).toBe('true');
  expect(dot.className).toMatch(/hollow/);
  expect(dot.className).toMatch(/pending/);
});

it('pending_pulse_lives_inside_the_motion_query', () => {
  const css = readFileSync('src/book/SourceList.module.css', 'utf8');
  const outside = css.replace(/@media[^{]*\{(?:[^{}]*\{[^{}]*\})*[^{}]*\}/g, '');
  expect(outside).not.toMatch(/animation\s*:/);
  const block = /@media \(prefers-reduced-motion: no-preference\)\s*\{[\s\S]*?animation:[^;]*1\.2s/.exec(css);
  expect(block).not.toBeNull();
  expect(css).toMatch(/opacity:\s*0\.45/);
});
