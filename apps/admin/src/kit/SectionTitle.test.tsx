import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { SectionTitle } from './SectionTitle';

describe('SectionTitle', () => {
  it('is an h2', () => {
    render(<SectionTitle>Da sistemare</SectionTitle>);
    expect(screen.getByRole('heading', { level: 2, name: 'Da sistemare' })).toBeInTheDocument();
  });
});
