import { useEffect, useState } from 'react';
import { api, type ClutterKind, type ClutterProgress } from './api';

export interface Clutter {
  status: 'looking' | 'stopped' | 'done';
  kinds: ClutterKind[];
  looked: ClutterProgress;
  driveBytes: number | null;
  problem?: string | undefined;
}

const NOTHING_FOUND: Clutter = {
  status: 'looking',
  kinds: [],
  looked: { folders: 0, files: 0, unopened: 0, programs: 0 },
  driveBytes: null,
};

/**
 * Finds files that aren't designs, in a folder and every folder inside it. A
 * new `query`, even if it's the same, looks again.
 */
export function useClutter(
  root: string | undefined,
  query: object | undefined,
) {
  const [clutter, setClutter] = useState(NOTHING_FOUND);
  const [lastQuery, setLastQuery] = useState(query);
  if (query !== lastQuery) {
    setLastQuery(query);
    setClutter(NOTHING_FOUND);
  }

  useEffect(() => {
    if (root === undefined || !query) return undefined;
    let isStale = false;
    const update = (change: Partial<Clutter>) => {
      if (!isStale) setClutter((old) => ({ ...old, ...change }));
    };
    api
      .findClutter(root, (looked) => update({ looked }))
      .then(
        ({ stopped, kinds, driveBytes }) =>
          update({ status: stopped ? 'stopped' : 'done', kinds, driveBytes }),
        (error) => update({ status: 'stopped', problem: String(error) }),
      );
    return () => {
      isStale = true;
    };
  }, [root, query]);

  /** After some of it has gone. */
  const setKinds = (kinds: ClutterKind[]) =>
    setClutter((old) => ({ ...old, kinds }));
  return { clutter, setKinds };
}
