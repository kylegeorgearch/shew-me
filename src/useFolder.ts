import { useEffect, useState } from 'react';
import { api, type OpenFolder, type Outcome } from './api';
import { rememberFolder } from './useHistory';

/** Results can arrive hundreds of times a second. Redrawing can't keep up. */
const UPDATE_EVERY_MS = 120;

const NOTHING_READ: ReadonlyMap<string, Outcome> = new Map();

/**
 * Opens a folder, then collects details of its designs as they are read. While
 * paused, such as during a search, it leaves the folder as it was.
 */
export function useFolder(
  path: string | undefined,
  refreshes: number,
  isPaused: boolean,
  /** List files that aren't designs too. */
  withOthers: boolean,
) {
  const [folder, setFolder] = useState<OpenFolder>();
  const [outcomes, setOutcomes] = useState(NOTHING_READ);
  const [problem, setProblem] = useState<string>();

  useEffect(() => {
    if (path === undefined || isPaused) return undefined;
    let isStale = false;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const read = new Map<string, Outcome>();
    const update = () => {
      timer = undefined;
      setOutcomes(new Map(read));
    };

    api
      .openFolder(path, withOthers, (design) => {
        if (isStale) return;
        read.set(design.path, design.outcome);
        timer ??= setTimeout(update, UPDATE_EVERY_MS);
      })
      .then(
        (opened) => {
          if (isStale) return;
          setFolder(opened);
          setOutcomes(new Map(read));
          setProblem(undefined);
          rememberFolder(opened.path);
        },
        (error) => {
          if (!isStale) setProblem(String(error));
        },
      );
    return () => {
      isStale = true;
      clearTimeout(timer);
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [path, refreshes, isPaused, withOthers]);

  return { folder, outcomes, problem };
}
