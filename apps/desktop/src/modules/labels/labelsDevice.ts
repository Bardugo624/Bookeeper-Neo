import { useCallback, useSyncExternalStore } from 'react';
import { FORMAT_IDS, FORMATS, type FormatId } from './sheetMath';

export const DEVICE_KEY = 'bookeeper.labels.device';

export interface LabelsDevice {
  format: FormatId;
  nextCell: Record<FormatId, number>;
  /** Printer shift, mm. */
  offset: { x: number; y: number };
}

export const DEFAULT_DEVICE: LabelsDevice = {
  format: 'dorso',
  nextCell: { dorso: 1, striscia: 1, grande: 1 },
  offset: { x: 0, y: 0 },
};

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;

function cell(v: unknown, format: FormatId): number {
  return typeof v === 'number' && Number.isInteger(v) && v >= 1 && v <= FORMATS[format].perSheet ? v : 1;
}

function mm(v: unknown): number {
  return typeof v === 'number' && Number.isFinite(v) ? Math.min(5, Math.max(-5, v)) : 0;
}

export function readDevice(): LabelsDevice {
  try {
    const raw = window.localStorage.getItem(DEVICE_KEY);
    if (raw === null) return DEFAULT_DEVICE;
    const v: unknown = JSON.parse(raw);
    if (!isRecord(v)) return DEFAULT_DEVICE;
    const next = isRecord(v.nextCell) ? v.nextCell : {};
    const off = isRecord(v.offset) ? v.offset : {};
    return {
      format: FORMAT_IDS.find((f) => f === v.format) ?? 'dorso',
      nextCell: { dorso: cell(next.dorso, 'dorso'), striscia: cell(next.striscia, 'striscia'), grande: cell(next.grande, 'grande') },
      offset: { x: mm(off.x), y: mm(off.y) },
    };
  } catch {
    return DEFAULT_DEVICE;
  }
}

const listeners = new Set<() => void>();
let cache: { raw: string | null; value: LabelsDevice } | null = null;

function rawNow(): string | null {
  try {
    return window.localStorage.getItem(DEVICE_KEY);
  } catch {
    return null;
  }
}

/** Last value that could not be written to storage; wins over storage until a write succeeds. */
let memory: LabelsDevice | null = null;

function current(): LabelsDevice {
  return memory ?? readDevice();
}

function snapshot(): LabelsDevice {
  if (memory) return memory;
  const raw = rawNow();
  if (!cache || cache.raw !== raw) cache = { raw, value: readDevice() };
  return cache.value;
}

export function writeDevice(next: LabelsDevice): void {
  try {
    window.localStorage.setItem(DEVICE_KEY, JSON.stringify(next));
    memory = null;
  } catch {
    // Storage may be blocked: keep the in-memory value for this session.
    memory = next;
  }
  for (const l of listeners) l();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => void listeners.delete(listener);
}

export interface UseLabelsDevice {
  format: FormatId;
  nextCell: number;
  offset: { x: number; y: number };
  device: LabelsDevice;
  setFormat: (format: FormatId) => void;
  /** Sets the next free cell of the current format (or of `format`). */
  setNextCell: (cell: number, format?: FormatId) => void;
  setOffset: (offset: { x: number; y: number }) => void;
}

/** The computer's label preferences: shared by every component, kept in `localStorage`. */
export function useLabelsDevice(): UseLabelsDevice {
  const device = useSyncExternalStore(subscribe, snapshot, () => DEFAULT_DEVICE);
  const setFormat = useCallback((format: FormatId) => writeDevice({ ...current(), format }), []);
  const setNextCell = useCallback((n: number, format?: FormatId) => {
    const d = current();
    const f = format ?? d.format;
    writeDevice({ ...d, nextCell: { ...d.nextCell, [f]: cell(n, f) } });
  }, []);
  const setOffset = useCallback((offset: { x: number; y: number }) => writeDevice({ ...current(), offset: { x: mm(offset.x), y: mm(offset.y) } }), []);
  return {
    format: device.format,
    nextCell: device.nextCell[device.format],
    offset: device.offset,
    device,
    setFormat,
    setNextCell,
    setOffset,
  };
}
