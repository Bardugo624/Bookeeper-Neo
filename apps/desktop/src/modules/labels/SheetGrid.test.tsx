import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { SheetGrid, type SheetGridProps } from './SheetGrid';

function show(over: Partial<SheetGridProps> = {}) {
  const onChoose = vi.fn();
  render(
    <div style={{ position: 'relative' }}>
      <button type="button">before</button>
      <SheetGrid
        format="dorso"
        label="Caselle"
        cell={(n) => ({ name: `Casella ${n}`, state: n < 3 ? 'used' : n === 3 ? 'start' : 'free' })}
        onChoose={onChoose}
        {...over}
      />
      <button type="button">after</button>
    </div>,
  );
  return { onChoose, user: userEvent.setup() };
}

describe('SheetGrid', () => {
  it('one_tab_stop', async () => {
    const { user } = show();
    await user.tab();
    expect(screen.getByRole('button', { name: 'before' })).toHaveFocus();
    await user.tab();
    // The start cell takes the focus; the others are out of the Tab order.
    expect(screen.getByRole('button', { name: 'Casella 3' })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole('button', { name: 'after' })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Casella 3' })).toHaveFocus();
  });

  it('arrows_move_without_choosing', async () => {
    const { user, onChoose } = show();
    await user.tab();
    await user.tab();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('button', { name: 'Casella 4' })).toHaveFocus();
    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('button', { name: 'Casella 9' })).toHaveFocus();
    await user.keyboard('{ArrowLeft}{ArrowUp}');
    expect(screen.getByRole('button', { name: 'Casella 3' })).toHaveFocus();
    await user.keyboard('{End}');
    expect(screen.getByRole('button', { name: 'Casella 65' })).toHaveFocus();
    await user.keyboard('{Home}');
    expect(screen.getByRole('button', { name: 'Casella 1' })).toHaveFocus();
    expect(onChoose).not.toHaveBeenCalled();
    // Leaving and coming back lands on the cell last focused.
    await user.tab();
    await user.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Casella 1' })).toHaveFocus();
  });

  it('enter_chooses', async () => {
    const { user, onChoose } = show();
    await user.tab();
    await user.tab();
    await user.keyboard('{ArrowRight}{Enter}');
    expect(onChoose).toHaveBeenLastCalledWith(4);
    await user.keyboard(' ');
    expect(onChoose).toHaveBeenCalledTimes(2);
    await user.click(screen.getByRole('button', { name: 'Casella 10' }));
    expect(onChoose).toHaveBeenLastCalledWith(10);
  });

  it('arrows_stop_at_the_edges', async () => {
    const { user } = show();
    await user.tab();
    await user.tab();
    await user.keyboard('{Home}{ArrowLeft}{ArrowUp}');
    expect(screen.getByRole('button', { name: 'Casella 1' })).toHaveFocus();
    await user.keyboard('{End}{ArrowRight}{ArrowDown}');
    expect(screen.getByRole('button', { name: 'Casella 65' })).toHaveFocus();
    // The end of a row is an edge too: 5 cells a row.
    screen.getByRole('button', { name: 'Casella 5' }).focus();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('button', { name: 'Casella 5' })).toHaveFocus();
    screen.getByRole('button', { name: 'Casella 6' }).focus();
    await user.keyboard('{ArrowLeft}');
    expect(screen.getByRole('button', { name: 'Casella 6' })).toHaveFocus();
  });

  it('tab_goes_to_a_start_moved_from_elsewhere', async () => {
    const grid = (start: number) => <SheetGrid format="dorso" label="Caselle" cell={(n) => ({ name: `Casella ${n}`, state: n === start ? 'start' : 'free' })} onChoose={() => {}} />;
    const user = userEvent.setup();
    const { rerender } = render(grid(25));
    await user.tab();
    await user.keyboard('{ArrowLeft}');
    expect(screen.getByRole('button', { name: 'Casella 24' })).toHaveFocus();
    await user.tab();
    rerender(grid(40));
    await user.tab();
    expect(screen.getByRole('button', { name: 'Casella 40' })).toHaveFocus();
  });

  it('a_disabled_cell_is_not_chosen', async () => {
    const { user, onChoose } = show({ cell: (n) => ({ name: `Casella ${n}`, state: 'free', disabled: n === 5 }) });
    await user.click(screen.getByRole('button', { name: 'Casella 5' }));
    expect(onChoose).not.toHaveBeenCalled();
    screen.getByRole('button', { name: 'Casella 5' }).focus();
    await user.keyboard('{Enter}');
    expect(onChoose).not.toHaveBeenCalled();
    expect(screen.getByRole('button', { name: 'Casella 5' })).toHaveAttribute('aria-disabled', 'true');
  });

  it('redo_and_mine_are_drawn_apart_from_the_focus', () => {
    show({ cell: (n) => ({ name: `Casella ${n}`, state: n === 1 ? 'redo' : n === 2 ? 'mine' : 'free', pressed: n === 1 }) });
    expect(screen.getByRole('button', { name: 'Casella 1' })).toHaveAttribute('data-state', 'redo');
    expect(screen.getByRole('button', { name: 'Casella 1' })).toHaveAttribute('aria-pressed', 'true');
    expect(screen.getByRole('button', { name: 'Casella 2' })).toHaveAttribute('data-state', 'mine');
  });
});
