import { api, type ClutterKind, type ClutterProgress } from './api';
import { useLookup, type Lookup } from './useLookup';

export interface Clutter extends Lookup {
  kinds: ClutterKind[];
  looked: ClutterProgress;
  driveBytes: number | null;
}

const NOTHING_FOUND: Clutter = {
  status: 'looking',
  kinds: [],
  looked: { folders: 0, files: 0, unopened: 0, programs: 0, isEmpty: false },
  driveBytes: null,
};

async function look(
  root: string,
  _query: object,
  update: (change: Partial<Clutter>) => void,
): Promise<Partial<Clutter>> {
  const { stopped, kinds, driveBytes } = await api.findClutter(root, (looked) =>
    update({ looked }),
  );
  return { status: stopped ? 'stopped' : 'done', kinds, driveBytes };
}

/**
 * Finds files that aren't designs, in a folder and every folder inside it. A
 * new `query`, even if it's the same, looks again.
 */
export function useClutter(
  root: string | undefined,
  query: object | undefined,
) {
  const [clutter, setClutter] = useLookup(NOTHING_FOUND, root, query, look);

  /** After some of it has gone. */
  const setKinds = (kinds: ClutterKind[]) =>
    setClutter((old) => ({ ...old, kinds }));
  return { clutter, setKinds };
}
