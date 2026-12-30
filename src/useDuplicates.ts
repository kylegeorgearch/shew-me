import { useEffect, useRef } from 'react';
import {
  api,
  type DesignFile,
  type DuplicatesReport,
  type Sameness,
} from './api';
import { useLookup, type Lookup } from './useLookup';

export interface Duplicates extends Lookup {
  sets: DesignFile[][];
  /** Missing until everything has been compared. */
  totals?: DuplicatesReport['totals'] | undefined;
  /** There were too many sets to show them all. */
  hasMore: boolean;
  /** Designs and folders looked at so far. */
  looked: { designs: number; folders: number; unopened: number };
}

const NOTHING_FOUND: Duplicates = {
  sets: [],
  hasMore: false,
  looked: { designs: 0, folders: 0, unopened: 0 },
  status: 'looking',
};

/** What to look for. A new one, even if it's the same, looks again. */
export interface DuplicatesQuery {
  sameness: Sameness;
}

async function look(
  root: string,
  { sameness }: DuplicatesQuery,
  update: (change: Partial<Duplicates>) => void,
): Promise<Partial<Duplicates>> {
  const { stopped, sets, totals } = await api.findDuplicates(
    root,
    sameness,
    (looked) => update({ looked }),
  );
  if (stopped) return { status: 'stopped' };
  return { status: 'done', sets, totals, hasMore: totals.sets > sets.length };
}

/** Finds matching designs in a folder and every folder inside it. */
export function useDuplicates(
  root: string | undefined,
  query: DuplicatesQuery | undefined,
  refreshes: number,
) {
  const [duplicates, setDuplicates] = useLookup(
    NOTHING_FOUND,
    root,
    query,
    look,
  );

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
  }, [root, refreshes, setDuplicates]);

  return duplicates;
}
