import { useCallback, useEffect, useRef, useState } from 'react';
import type { Engine } from '../engine';
import { MIN_QUERY, type SearchHit } from '../ui/panel';

/**
 * Searches the book as the person types; a new query stops the one before. The query, the results and their place
 * stay while the book is open: only clearing the field drops the search. The marks are on the page only while search
 * is `open`: leaving it takes them off, coming back draws them again without searching (a search that was still
 * running when the person left is run again). `keepMarks` holds them after the sheet closes (a phone result was
 * chosen) until `releaseMarks`, or until the panel (`panel`, on any tab) opens again.
 */
export function useSearch(engine: Engine | null, open = true, panel = open) {
  const [query, setQuery] = useState('');
  const [kept, setKept] = useState(false);
  const active = open || kept;
  // Opening the panel again, on any tab, ends a hold left by an earlier pick.
  useEffect(() => {
    if (panel || open) setKept(false);
  }, [panel, open]);
  const marked = useRef(false);
  const [results, setResults] = useState<SearchHit[]>([]);
  const [progress, setProgress] = useState(0);
  const [done, setDone] = useState(true);
  const [run, setRun] = useState(0);
  const hidden = useRef(false);
  const stale = useRef(false);
  const live = useRef({ query: '', done: true });
  live.current = { query, done };

  // Leaving takes the marks off the page; coming back puts them on again, or searches again if the search was cut.
  useEffect(() => {
    if (!engine) return;
    if (!active) {
      if (live.current.query.trim().length < MIN_QUERY || hidden.current || stale.current) return;
      if (live.current.done) {
        hidden.current = true;
        engine.showSearchMarks(false);
      } else {
        stale.current = true;
        engine.stopSearch();
      }
    } else if (stale.current) {
      stale.current = false;
      setRun((n) => n + 1);
    } else if (hidden.current) {
      hidden.current = false;
      engine.showSearchMarks(true);
    }
  }, [engine, active]);

  useEffect(() => {
    if (!engine) return;
    const q = query.trim();
    hidden.current = false;
    stale.current = false;
    setResults([]);
    setProgress(0);
    if (q.length < MIN_QUERY) {
      // `stopSearch` does nothing once a search is finished, but its marks are still drawn: an empty query tells
      // the frame to take them off.
      if (marked.current) {
        marked.current = false;
        void engine.search('', () => undefined, () => undefined);
      }
      setDone(true);
      return;
    }
    setDone(false);
    marked.current = true;
    let current = true;
    let n = 0;
    void engine
      .search(
        q,
        (r) => {
          if (!current) return;
          setResults((list) => [
            ...list,
            { id: `${r.cfi}#${n++}`, cfi: r.cfi, fraction: r.fraction, sectionLabel: r.sectionLabel, pre: r.pre, match: r.match, post: r.post },
          ]);
        },
        (f) => current && setProgress(f),
      )
      .then(() => {
        if (current && !stale.current) {
          setProgress(1);
          setDone(true);
        }
      });
    return () => {
      current = false;
    };
  }, [engine, query, run]);

  const clear = useCallback(() => setQuery(''), []);
  const keepMarks = useCallback(() => setKept(true), []);
  const releaseMarks = useCallback(() => setKept(false), []);
  return { query, setQuery, results, progress, done, clear, keepMarks, releaseMarks };
}
