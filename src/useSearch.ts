import { useEffect, useRef, useState } from 'react';
import { api, type DesignFile, type SearchQuery } from './api';

const WAIT_FOR_TYPING_MS = 400;

export interface Search {
  designs: DesignFile[];
  /** Designs and folders looked at so far. */
  looked: { designs: number; folders: number; unopened: number };
  isSearching: boolean;
  /** There were too many to show them all. */
  hasMore: boolean;
  problem?: string;
}

const NOTHING_FOUND: Search = {
  designs: [],
  looked: { designs: 0, folders: 0, unopened: 0 },
  isSearching: true,
  hasMore: false,
};

/** Whether anything has been asked for. */
export function isBlank(query: SearchQuery) {
  return Object.entries(query).every(([, value]) =>
    typeof value === 'string' ? value.trim() === '' : value === undefined,
  );
}

/**
 * Finds designs in a folder and every folder inside it, showing them as they
 * are found. Without a query, nothing happens.
 */
export function useSearch(
  root: string | undefined,
  query: SearchQuery | undefined,
  refreshes: number,
  /** Designs bigger than this are broken, in millimetres. 0 is no limit. */
  maxSize: number,
) {
  const [search, setSearch] = useState(NOTHING_FOUND);
  // Don't show what the last search found when a new one starts.
  const isActive = root !== undefined && query !== undefined;
  const [wasActive, setWasActive] = useState(isActive);
  if (isActive !== wasActive) {
    setWasActive(isActive);
    setSearch(NOTHING_FOUND);
  }
  const lastQuery = useRef<SearchQuery>(undefined);

  useEffect(() => {
    if (root === undefined || !query) {
      lastQuery.current = undefined;
      return undefined;
    }
    let isStale = false;
    const update = (change: Partial<Search>) => {
      if (!isStale) setSearch((old) => ({ ...old, ...change }));
    };
    update({ isSearching: true });
    const start = async () => {
      if (isStale) return;
      // Until something is reported, the last results stay on screen.
      let designs: DesignFile[] = [];
      const wanted = { ...query, maxSize: maxSize || undefined };
      try {
        const { hasMore } = await api.search(root, wanted, (found) => {
          designs = [...designs, ...found.designs];
          update({ designs, looked: found.progress, problem: undefined });
        });
        update({ designs, isSearching: false, hasMore });
      } catch (error) {
        update({ designs: [], isSearching: false, problem: String(error) });
      }
    };
    const isTyping = lastQuery.current !== query;
    lastQuery.current = query;
    const timer = setTimeout(
      () => void start(),
      isTyping ? WAIT_FOR_TYPING_MS : 0,
    );
    return () => {
      isStale = true;
      clearTimeout(timer);
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing searches again
  }, [root, query, refreshes, maxSize]);

  return search;
}
