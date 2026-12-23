import { useEffect, useState } from 'react';
import { api, type Folder } from './api';

/** Few enough that a slow drive soon gives some answers. */
const BATCH = 20;

/**
 * The paths of folders with no folders inside. Until a folder has been
 * checked, it's treated as having some, so it can still be opened.
 */
export function useEmptyFolders(folders: Folder[] | undefined) {
  const [empty, setEmpty] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    if (!folders) return undefined;
    let isStale = false;
    const check = async () => {
      for (let start = 0; start < folders.length; start += BATCH) {
        const paths = folders
          .slice(start, start + BATCH)
          .map((item) => item.path);
        // One batch at a time, so the drive can get on with other things.
        // oxlint-disable-next-line no-await-in-loop
        const found = await api.withoutSubfolders(paths);
        if (isStale) return;
        setEmpty((before) => {
          const after = new Set(before);
          paths.forEach((path) => after.delete(path));
          found.forEach((path) => after.add(path));
          return after;
        });
      }
    };
    // Without an answer, folders just keep their arrows.
    check().catch(() => {});
    return () => {
      isStale = true;
    };
  }, [folders]);
  return empty;
}
