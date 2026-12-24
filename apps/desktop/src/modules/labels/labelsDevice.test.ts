import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import { clearLegacyCells, DEFAULT_DEVICE, DEVICE_KEY, readDevice, writeDevice, useLabelsDevice } from './labelsDevice';

afterEach(() => window.localStorage.clear());

describe('labels device', () => {
  it('defaults_when_storage_is_empty_or_broken', () => {
    expect(readDevice()).toEqual(DEFAULT_DEVICE);
    window.localStorage.setItem(DEVICE_KEY, '{not json');
    expect(readDevice()).toEqual(DEFAULT_DEVICE);
    window.localStorage.setItem(DEVICE_KEY, JSON.stringify({ format: 'x', nextCell: { dorso: 999 }, offset: { x: 'a' } }));
    expect(readDevice()).toEqual(DEFAULT_DEVICE);
    const { result } = renderHook(() => useLabelsDevice());
    expect(result.current).toMatchObject({ format: 'dorso', offset: { x: 0, y: 0 } });
  });

  it('saves_format_and_offset', () => {
    const { result } = renderHook(() => useLabelsDevice());
    act(() => result.current.setFormat('grande'));
    act(() => result.current.setOffset({ x: 1.5, y: -2 }));
    expect(result.current).toMatchObject({ format: 'grande', offset: { x: 1.5, y: -2 } });
    expect(JSON.parse(window.localStorage.getItem(DEVICE_KEY) ?? '')).toEqual({
      format: 'grande',
      nextCell: { dorso: 1, striscia: 1, grande: 1 },
      offset: { x: 1.5, y: -2 },
    });
  });

  it('clearing_the_legacy_cells_keeps_the_rest', () => {
    writeDevice({ format: 'grande', nextCell: { dorso: 25, striscia: 1, grande: 3 }, offset: { x: 1, y: 0 } });
    expect(readDevice().nextCell).toEqual({ dorso: 25, striscia: 1, grande: 3 });
    clearLegacyCells();
    expect(readDevice()).toEqual({ ...DEFAULT_DEVICE, format: 'grande', offset: { x: 1, y: 0 } });
    writeDevice(DEFAULT_DEVICE);
  });

  it('blocked_storage_keeps_each_change_in_memory', () => {
    const spy = vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => {
      throw new Error('blocked');
    });
    try {
      const { result } = renderHook(() => useLabelsDevice());
      act(() => result.current.setFormat('grande'));
      act(() => result.current.setOffset({ x: 2, y: 0 }));
      expect(result.current).toMatchObject({ format: 'grande', offset: { x: 2, y: 0 } });
    } finally {
      spy.mockRestore();
      writeDevice(DEFAULT_DEVICE);
    }
  });
});
