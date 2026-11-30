import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { Panel } from './Panel';

describe('Panel', () => {
  it('wraps its children in a div', () => {
    render(<Panel data-testid="p">dentro</Panel>);
    expect(screen.getByTestId('p').tagName).toBe('DIV');
    expect(screen.getByText('dentro')).toBeInTheDocument();
  });

  it('can be an article, and takes a class', () => {
    render(
      <Panel as="article" className="mia" aria-label="Scheda">
        x
      </Panel>,
    );
    const card = screen.getByRole('article', { name: 'Scheda' });
    expect(card).toHaveClass('mia');
  });
});
