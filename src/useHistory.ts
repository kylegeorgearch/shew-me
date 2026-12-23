import { useCallback, useState } from 'react';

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

  return {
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
