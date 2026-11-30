import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { StatusDot } from './StatusDot';

describe('StatusDot', () => {
  it.each(['ok', 'warn', 'work', 'unknown'] as const)('marks the %s tone', (tone) => {
    const { container } = render(<StatusDot tone={tone} />);
    expect(container.firstElementChild).toHaveAttribute('data-tone', tone);
  });

  it('is decoration without a label, and an image with one', () => {
    const { container, rerender } = render(<StatusDot tone="ok" />);
    expect(container.firstElementChild).toHaveAttribute('aria-hidden', 'true');
    rerender(<StatusDot tone="warn" label="Da sistemare" />);
    expect(screen.getByRole('img', { name: 'Da sistemare' })).toBeInTheDocument();
  });

  it('is painted from the tokens of the sketches, and never red', () => {
    const css = readFileSync(join(__dirname, 'StatusDot.module.css'), 'utf8');
    for (const token of ['--bk-ok', '--bk-warn', '--bk-accent-control', '--bk-accent-surface-strong', '--bk-border-strong']) {
      expect(css).toContain(`var(${token})`);
    }
    expect(css).not.toMatch(/danger|\bred\b/i);
  });

  it('breathes only where motion is allowed', () => {
    const css = readFileSync(join(__dirname, 'StatusDot.module.css'), 'utf8');
    expect(css.indexOf('animation:')).toBeGreaterThan(css.indexOf('prefers-reduced-motion: no-preference'));
  });
});
