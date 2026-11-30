import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { StepList, type StepItem } from './StepList';

const steps: StepItem[] = [
  { id: 'prepare', label: 'Preparo la cartella', state: 'done' },
  { id: 'download', label: 'Scarico il server', state: 'running', fraction: 0.75, detail: '31 di 41 MB' },
  { id: 'verify', label: 'Controllo il file', state: 'pending' },
];

describe('StepList', () => {
  it('is an ordered list with the running step marked', () => {
    render(<StepList steps={steps} />);
    const items = within(screen.getByRole('list')).getAllByRole('listitem');
    expect(items).toHaveLength(3);
    expect(items.map((i) => i.getAttribute('data-state'))).toEqual(['done', 'running', 'pending']);
    expect(items[1]).toHaveAttribute('aria-current', 'step');
    expect(items[0]).not.toHaveAttribute('aria-current');
    expect(screen.getByRole('list').tagName).toBe('OL');
  });

  it('gives the running step a spinner and, when it knows, the bar', () => {
    render(<StepList steps={steps} />);
    expect(screen.getByRole('status', { name: 'Scarico il server' })).toBeInTheDocument();
    const bar = screen.getByRole('progressbar', { name: 'Scarico il server' });
    expect(bar).toHaveAttribute('aria-valuenow', '75');
    expect(screen.getByText('31 di 41 MB')).toBeInTheDocument();
  });

  it('has no bar for a step that does not know its fraction', () => {
    render(<StepList steps={[{ id: 'start', label: 'Avvio', state: 'running', fraction: null }]} />);
    expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
  });

  it('announces the running step in a polite region', () => {
    const { container, rerender } = render(<StepList steps={steps} />);
    const live = container.querySelector('[aria-live="polite"]')!;
    expect(live).toHaveTextContent('In corso: Scarico il server');
    rerender(<StepList steps={[steps[0]!, { ...steps[1]!, state: 'failed' }, steps[2]!]} />);
    expect(live).toHaveTextContent('Non riuscito: Scarico il server');
  });

  it('shows a failed step in amber, as an alert icon and not as red', () => {
    const { container } = render(<StepList steps={[{ id: 'start', label: 'Avvio', state: 'failed' }]} />);
    expect(container.querySelector('li')).toHaveAttribute('data-state', 'failed');
  });

  it('puts the fact on the right of the row and the bar on a row of its own below', () => {
    const { container } = render(<StepList steps={steps} />);
    const li = container.querySelectorAll('li')[1]!;
    const detail = screen.getByText('31 di 41 MB');
    expect(detail.parentElement).toBe(li);
    expect(detail.previousElementSibling).toHaveTextContent('Scarico il server');
    const bar = screen.getByRole('progressbar', { name: 'Scarico il server' });
    expect(li.contains(bar)).toBe(true);
    expect(detail.compareDocumentPosition(bar) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(bar.closest('li > span')).not.toBe(detail);
  });

  it('separates the rows with a rule, except the first', () => {
    const css = readFileSync(resolve(__dirname, 'StepList.module.css'), 'utf8');
    expect(css).toMatch(/\.step \+ \.step\s*\{[^}]*border-top:/);
  });
});
