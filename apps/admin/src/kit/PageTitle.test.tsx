import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { PageTitle } from './PageTitle';

describe('PageTitle', () => {
  it('has the title, the line under it and the actions', () => {
    render(<PageTitle title="Persone" subtitle="Chi usa questa libreria" actions={<button type="button">Invita</button>} />);
    expect(screen.getByRole('heading', { level: 1, name: 'Persone' })).toBeInTheDocument();
    expect(screen.getByText('Chi usa questa libreria')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Invita' })).toBeInTheDocument();
  });

  it('is only the title without the rest', () => {
    const { container } = render(<PageTitle title="Log" />);
    expect(container.querySelector('p')).toBeNull();
    expect(screen.queryByRole('button')).not.toBeInTheDocument();
  });

  it('keeps the actions in the block of the title, aligned to its bottom', () => {
    render(<PageTitle title="Persone" actions={<button type="button">Invita</button>} />);
    const head = screen.getByRole('banner');
    expect(head).toContainElement(screen.getByRole('button', { name: 'Invita' }));
    const css = readFileSync(resolve(__dirname, 'PageTitle.module.css'), 'utf8');
    expect(css).toMatch(/\.head\s*\{[^}]*align-items:\s*flex-end/);
  });
});
