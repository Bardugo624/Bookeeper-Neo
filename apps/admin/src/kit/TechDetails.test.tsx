import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import type { TechLine } from '../bridge/types';
import { MAX_TECH_LINES, TechDetails } from './TechDetails';

const line = (text: string, kind: TechLine['kind'] = 'out'): TechLine => ({ serverId: 's1', op: 'install', kind, text });

describe('TechDetails', () => {
  it('is closed at first', () => {
    render(<TechDetails lines={[line('uno')]} />);
    const toggle = screen.getByRole('button', { name: 'Dettagli tecnici' });
    expect(toggle).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByText('uno')).not.toBeInTheDocument();
  });

  it('opens, with a mark for each kind of line', async () => {
    render(<TechDetails lines={[line('docker ps', 'cmd'), line('ok'), line('fatto', 'ok'), line('no', 'err')]} />);
    await userEvent.click(screen.getByRole('button', { name: 'Dettagli tecnici' }));
    expect(screen.getByText('$ docker ps')).toBeInTheDocument();
    expect(screen.getByText('✓ fatto')).toBeInTheDocument();
    expect(screen.getByText('✗ no')).toBeInTheDocument();
  });

  it('shows the last 200 lines', async () => {
    const lines = Array.from({ length: MAX_TECH_LINES + 5 }, (_, i) => line(`riga ${i}`));
    render(<TechDetails lines={lines} />);
    await userEvent.click(screen.getByRole('button', { name: 'Dettagli tecnici' }));
    expect(screen.queryByText('riga 4')).not.toBeInTheDocument();
    expect(screen.getByText('riga 5')).toBeInTheDocument();
    expect(screen.getByText(`riga ${MAX_TECH_LINES + 4}`)).toBeInTheDocument();
  });

  it('scrolls to the end by itself', async () => {
    const lines = [line('uno')];
    const { rerender } = render(<TechDetails lines={lines} />);
    await userEvent.click(screen.getByRole('button', { name: 'Dettagli tecnici' }));
    const log = screen.getByLabelText('Dettagli tecnici', { selector: 'pre' });
    Object.defineProperty(log, 'scrollHeight', { configurable: true, value: 900 });
    rerender(<TechDetails lines={[...lines, line('due')]} />);
    expect(log.scrollTop).toBe(900);
  });
});
