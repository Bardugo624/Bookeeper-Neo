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
});
