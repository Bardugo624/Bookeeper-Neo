import { act, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { renderWithBridge } from '../shell/testing';
import { COPIED_MS, CopyField } from './CopyField';

describe('CopyField', () => {
  it('shows the value in monospace and «Copia»', () => {
    renderWithBridge(<CopyField value="ABCD-EFGH-JKLM" label="Codice" />);
    expect(screen.getByText('ABCD-EFGH-JKLM').tagName).toBe('CODE');
    expect(screen.getByText('Codice')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Copia' })).toBeInTheDocument();
  });

  it('copies through the bridge, says «Copiata» for 2 seconds, then «Copia» again', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const { bridge } = renderWithBridge(<CopyField value="valore" />);
      await userEvent.click(screen.getByRole('button', { name: 'Copia' }));
      expect(bridge.calls.find((c) => c.method === 'copyText')?.args).toEqual(['valore']);
      expect(await screen.findByRole('button', { name: 'Copiata' })).toBeInTheDocument();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(COPIED_MS + 10);
      });
      expect(screen.getByRole('button', { name: 'Copia' })).toBeInTheDocument();
    } finally {
      vi.useRealTimers();
    }
  });

  it('is one line with the whole value in title, and «Copia» inside the field', () => {
    renderWithBridge(<CopyField value="https://esempio.it/molto/lungo" />);
    const code = screen.getByText('https://esempio.it/molto/lungo');
    expect(code).toHaveAttribute('title', 'https://esempio.it/molto/lungo');
    expect(code.parentElement).toContainElement(screen.getByRole('button', { name: 'Copia' }));
  });

  it('marks the large size', () => {
    const { container } = renderWithBridge(<CopyField value="x" size="lg" />);
    expect(container.querySelector('[data-size="lg"]')).not.toBeNull();
    expect(renderWithBridge(<CopyField value="y" />).container.querySelector('[data-size="md"]')).not.toBeNull();
  });

  it('does not say «Copiata» when the copy failed', async () => {
    renderWithBridge(<CopyField value="valore" />, { data: { errors: { copyText: 'io' } } });
    await userEvent.click(screen.getByRole('button', { name: 'Copia' }));
    expect(screen.queryByRole('button', { name: 'Copiata' })).not.toBeInTheDocument();
  });
});
