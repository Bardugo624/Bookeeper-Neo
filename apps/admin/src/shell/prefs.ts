import { useSyncExternalStore } from 'react';
import type { Channel } from '../bridge/types';

export interface Pref<T extends string> {
  get(): T;
  set(value: T): void;
  subscribe(listener: () => void): () => void;
  use(): [T, (value: T) => void];
}

/** A choice kept in `localStorage`. Storage can throw or be empty: the choice then lives in memory only. */
export function createPref<T extends string>(key: string, values: readonly T[], fallback: T): Pref<T> {
  let memory: T = fallback;
  const listeners = new Set<() => void>();
  const get = (): T => {
    try {
      const stored = localStorage.getItem(key);
      if (stored !== null && (values as readonly string[]).includes(stored)) return stored as T;
    } catch {
      // Blocked storage: fall through to the memory.
    }
    return memory;
  };
  const set = (value: T) => {
    memory = value;
    try {
      localStorage.setItem(key, value);
    } catch {
      // The memory keeps it until the window closes.
    }
    listeners.forEach((l) => l());
  };
  const subscribe = (listener: () => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };
  return { get, set, subscribe, use: () => [useSyncExternalStore(subscribe, get, () => fallback), set] };
}

export const LOCALE_CHOICES = ['system', 'it', 'en'] as const;
export const THEME_CHOICES = ['system', 'light', 'dark'] as const;
export const CHANNEL_CHOICES = ['stable', 'beta'] as const satisfies readonly Channel[];

export const localePref = createPref('bk-admin-locale', LOCALE_CHOICES, 'system');
export const themePref = createPref('bk-admin-theme', THEME_CHOICES, 'system');
/** The channel of Admin's own updates. */
export const channelPref = createPref<Channel>('bk-admin-channel', CHANNEL_CHOICES, 'stable');
