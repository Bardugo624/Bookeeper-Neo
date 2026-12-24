import { useEffect, type RefObject } from 'react';

/** Room a message with an action needs under the bar, and the gap it keeps above it. */
const ROOM = 110;
const GAP = 8;

/**
 * The messages of the app sit in the bottom corner, where the page keeps its bar: while the bar is there they
 * rise above it, so neither «Anteprima» nor the answers are covered.
 */
export function useToastLift(page: RefObject<HTMLElement | null>, foot: RefObject<HTMLElement | null>, active: boolean): void {
  useEffect(() => {
    const bar = foot.current?.firstElementChild?.firstElementChild;
    if (!active || !bar || !page.current || typeof ResizeObserver === 'undefined') return;
    const root = document.documentElement;
    const measure = () => {
      const box = bar.getBoundingClientRect();
      const covered = window.innerHeight - box.bottom < ROOM;
      root.style.setProperty('--bk-toast-bottom', covered ? `${Math.ceil(window.innerHeight - box.top + GAP)}px` : null);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(bar);
    observer.observe(page.current);
    window.addEventListener('resize', measure);
    return () => {
      observer.disconnect();
      window.removeEventListener('resize', measure);
      root.style.removeProperty('--bk-toast-bottom');
    };
  }, [page, foot, active]);
}
