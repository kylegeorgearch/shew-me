import { useEffect, useState } from 'react';

/** What looking through many folders has found so far. */
export interface Lookup {
  status: 'looking' | 'stopped' | 'done';
  problem?: string | undefined;
}

/**
 * Looks through a folder and every folder inside it. A new `query`, even if it's
 * the same, starts again from `nothing`. `look` must stay the same function. It
 * can call `update` as it goes, and resolves to what changed at the end.
 */
export function useLookup<Found extends Lookup, Query>(
  nothing: Found,
  root: string | undefined,
  query: Query | undefined,
  look: (
    root: string,
    query: Query,
    update: (change: Partial<Found>) => void,
  ) => Promise<Partial<Found>>,
) {
  const [found, setFound] = useState(nothing);
  const [lastQuery, setLastQuery] = useState(query);
  if (query !== lastQuery) {
    setLastQuery(query);
    setFound(nothing);
  }

  useEffect(() => {
    if (root === undefined || query === undefined) return undefined;
    let isStale = false;
    const update = (change: Partial<Found>) => {
      if (!isStale) setFound((old) => ({ ...old, ...change }));
    };
    look(root, query, update).then(update, (error) => {
      if (isStale) return;
      setFound((old) => ({
        ...old,
        status: 'stopped',
        problem: String(error),
      }));
    });
    return () => {
      isStale = true;
    };
  }, [root, query, look]);

  return [found, setFound] as const;
}
