import { useEffect, useRef, useState } from 'react';

/**
 * Counts the changes of `signature` after the first render. A card gives it as `key` to what changes (and plays the
 * fade only when the count is above 0), so the first paint stays still and every later change dissolves in.
 */
export function useSwap(signature: string): number {
  const last = useRef(signature);
  const [swaps, setSwaps] = useState(0);
  useEffect(() => {
    if (last.current === signature) return;
    last.current = signature;
    setSwaps((n) => n + 1);
  }, [signature]);
  return swaps;
}
