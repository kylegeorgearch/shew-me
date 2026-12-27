import { useEffect, useRef, useState } from 'react';
import { api, type Folder, type Places } from './api';

const CHECK_EVERY_MS = 2000;

const NONE_YET: Places = { folders: [], isLooking: false };

/**
 * Where the folder tree starts. Watches for drives being plugged in and
 * unplugged, or taking a while to answer. Calls `refresh` when the open folder
 * goes or comes back.
 */
export function usePlaces(
  current: string | undefined,
  hasProblem: boolean,
  refreshes: number,
  refresh: () => void,
) {
  const [places, setPlaces] = useState(NONE_YET);
  useEffect(() => {
    void api.places().then(setPlaces);
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [refreshes]);

  /** Whether the open folder was there when last checked. */
  const wasThere = useRef<boolean>(undefined);
  useEffect(() => {
    wasThere.current = undefined;
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- a different folder starts again
  }, [current]);

  useEffect(() => {
    let isStale = false;
    let isChecking = false;
    const check = async () => {
      // A slow drive could take longer than the time between checks.
      if (isChecking || document.hidden) return;
      isChecking = true;
      try {
        const latest = await api.places();
        const isThere = current === undefined || (await api.isThere(current));
        if (isStale) return;
        setPlaces((old) => (isSame(old, latest) ? old : latest));
        const before = wasThere.current ?? !hasProblem;
        wasThere.current = isThere;
        if (before !== isThere) refresh();
      } finally {
        isChecking = false;
      }
    };
    // If a check fails, there's another one soon.
    const timer = setInterval(
      () => void check().catch(() => {}),
      CHECK_EVERY_MS,
    );
    return () => {
      isStale = true;
      clearInterval(timer);
    };
  }, [current, hasProblem, refresh]);

  return places;
}

function isSame(a: Places, b: Places) {
  return a.isLooking === b.isLooking && areSame(a.folders, b.folders);
}

function areSame(a: Folder[], b: Folder[]) {
  return (
    a.length === b.length &&
    a.every(({ path, name }, i) => path === b[i]!.path && name === b[i]!.name)
  );
}
