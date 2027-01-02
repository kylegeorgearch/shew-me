import { useCallback, useState } from 'react';
import { parentPath } from './format';
import type { Move } from './api';
import { isWithin, pathAfter } from './items';

const LAST_FOLDER = 'lastFolder';

interface Visits {
  paths: string[];
  index: number;
}

/** The folders visited, like a web browser's back and forward buttons. */
export function useHistory() {
  const [visits, setVisits] = useState<Visits>(() => {
    const last = localStorage.getItem(LAST_FOLDER);
    return { paths: last ? [last] : [], index: 0 };
  });

  const visit = useCallback((path: string) => {
    setVisits((old) => {
      if (old.paths[old.index] === path) return old;
      const paths = [...old.paths.slice(0, old.index + 1), path];
      return { paths, index: paths.length - 1 };
    });
  }, []);

  const move = useCallback((by: -1 | 1) => {
    setVisits((old) => {
      const index = old.index + by;
      return index in old.paths ? { ...old, index } : old;
    });
  }, []);

  /** Goes to the nearest folder that's still there, if any of these had it. */
  const forget = useCallback((removed: string[]) => {
    const nearest = (path: string): string => {
      const gone = removed.find((folder) => isWithin(path, [folder]));
      return gone === undefined ? path : nearest(parentPath(gone));
    };
    setVisits((old) => {
      const paths: string[] = [];
      let { index } = old;
      old.paths.map(nearest).forEach((path, position) => {
        // Going back to the same folder would look like nothing happened.
        if (path !== paths.at(-1)) paths.push(path);
        if (position === old.index) index = paths.length - 1;
      });
      return { paths, index };
    });
  }, []);

  /** Stays in the same folders after any of them were moved or renamed. */
  const follow = useCallback((moves: Move[]) => {
    setVisits(({ paths, index }) => ({
      paths: paths.map((path) => pathAfter(path, moves)),
      index,
    }));
  }, []);

  return {
    forget,
    follow,
    current: visits.paths[visits.index],
    canGoBack: visits.index > 0,
    canGoForward: visits.index < visits.paths.length - 1,
    visit,
    back: useCallback(() => move(-1), [move]),
    forward: useCallback(() => move(1), [move]),
  };
}

export function rememberFolder(path: string) {
  localStorage.setItem(LAST_FOLDER, path);
}
