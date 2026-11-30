import { useEffect, useSyncExternalStore } from 'react';
import { themePref } from '../shell/prefs';

const QUERY = '(prefers-color-scheme: dark)';

/** `html.dark` follows the Settings choice: system (and its changes), light or dark. `forced` (the mock) wins. */
export function useTheme(forced?: 'dark'): void {
  const pref = useSyncExternalStore(themePref.subscribe, themePref.get, () => 'system' as const);
  useEffect(() => {
    const root = document.documentElement;
    if (forced === 'dark' || pref === 'dark') {
      root.classList.add('dark');
      return;
    }
    if (pref === 'light') {
      root.classList.remove('dark');
      return;
    }
    if (typeof window.matchMedia !== 'function') return;
    const query = window.matchMedia(QUERY);
    const apply = () => root.classList.toggle('dark', query.matches);
    apply();
    query.addEventListener('change', apply);
    return () => query.removeEventListener('change', apply);
  }, [forced, pref]);
}
