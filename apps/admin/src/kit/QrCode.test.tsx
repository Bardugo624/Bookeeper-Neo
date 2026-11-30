import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { QrCode, qrMatrix } from './QrCode';

describe('QrCode', () => {
  it('draws the code as one path, with an accessible name', () => {
    render(<QrCode text="https://libri.famigliarossi.it/#/pair?code=ABCD" label="Codice QR dell’invito" />);
    const svg = screen.getByRole('img', { name: 'Codice QR dell’invito' });
    expect(svg.querySelectorAll('path')).toHaveLength(1);
    expect(svg.querySelector('path')!.getAttribute('d')).toMatch(/^M\d+ \d+h1v1h-1z/);
  });

  it('encodes locally: the same text gives the same matrix, another text another', () => {
    expect(qrMatrix('a')).toEqual(qrMatrix('a'));
    expect(qrMatrix('a').path).not.toBe(qrMatrix('b').path);
    expect(qrMatrix('a').size).toBeGreaterThanOrEqual(21);
  });
});
