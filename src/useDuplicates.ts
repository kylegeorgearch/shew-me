import { useEffect, useRef, useState } from 'react';
import {
  api,
  type DesignFile,
  type DuplicatesReport,
  type Sameness,
} from './api';

export interface Duplicates {
  sets: DesignFile[][];
  /** Missing until everything has been compared. */
  totals?: DuplicatesReport['totals'] | undefined;
  /** Designs and folders looked at so far. */
  looked: { designs: number; folders: number; unopened: number };
  status: 'looking' | 'stopped' | 'done';
  problem?: string | undefined;
}

const NOTHING_FOUND: Duplicates = {
  sets: [],
  looked: { designs: 0, folders: 0, unopened: 0 },
  status: 'looking',
};

/** What to look for. A new one, even if it's the same, looks again. */
export interface DuplicatesQuery {
  sameness: Sameness;
}

/** Finds matching designs in a folder and every folder inside it. */
export function useDuplicates(
  root: string | undefined,
  query: DuplicatesQuery | undefined,
  refreshes: number,
) {
  const [duplicates, setDuplicates] = useState(NOTHING_FOUND);
  const [lastQuery, setLastQuery] = useState(query);
  if (query !== lastQuery) {
    setLastQuery(query);
    setDuplicates(NOTHING_FOUND);
  }

  useEffect(() => {
    if (root === undefined || !query) return undefined;
    let isStale = false;
    const update = (change: Partial<Duplicates>) => {
      if (!isStale) setDuplicates((old) => ({ ...old, ...change }));
    };
    api
      .findDuplicates(root, query.sameness, (looked) => update({ looked }))
      .then(
        ({ stopped, sets, totals }) =>
          update(
            stopped ? { status: 'stopped' } : { status: 'done', sets, totals },
          ),
        (error) => update({ status: 'stopped', problem: String(error) }),
      );
    return () => {
      isStale = true;
    };
  }, [root, query]);

  // Comparing everything again after each deletion would take too long, so just
  // leave out whatever has gone.
  const latest = useRef(duplicates.sets);
  useEffect(() => {
    latest.current = duplicates.sets;
  }, [duplicates.sets]);
  useEffect(() => {
    const paths = latest.current.flat().map((design) => design.path);
    if (paths.length === 0) return undefined;
    let isStale = false;
    const check = async () => {
      const left = new Set(await api.whichExist(paths));
      if (left.size === paths.length) return;
      // They haven't gone if their drive was only unplugged.
      if (!root || !(await api.isThere(root)) || isStale) return;
      setDuplicates((old) => ({
        ...old,
        totals: undefined,
        sets: old.sets
          .map((set) => set.filter((design) => left.has(design.path)))
          .filter((set) => set.length > 1),
      }));
    };
    // If it can't check, they just stay on screen.
    check().catch(() => {});
    return () => {
      isStale = true;
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing checks again
  }, [root, refreshes]);

  return duplicates;
}
