import { useMemo, useState } from 'react';
import type {
  DesignFile,
  Folder,
  OtherFile,
  Outcome,
  SearchQuery,
} from './api';
import type { Settings } from './settings';
import { useClutter } from './useClutter';
import { useDuplicates, type DuplicatesQuery } from './useDuplicates';
import { useFolder } from './useFolder';
import { isBlank, useSearch } from './useSearch';

/** Something shown above the designs, which can change which ones are shown. */
export type Panel =
  | { kind: 'search'; query: SearchQuery }
  | { kind: 'duplicates'; query: DuplicatesQuery }
  /** `look` goes up each time it looks again. */
  | { kind: 'cleanUp'; look: number };

/** What can be selected at the moment. */
export interface Shown {
  /** Changes when something else is shown, but not when it's only updated. */
  id: string;
  /** The folder it's all in. Missing if it came from many folders. */
  path?: string | undefined;
  folders: Folder[];
  archives: Folder[];
  designs: DesignFile[];
  /** Files that aren't designs. */
  others: OtherFile[];
}

/** Always the same one, so the folder tree isn't drawn every time. */
const NO_TRAIL: Folder[] = [];

const NO_OUTCOMES: ReadonlyMap<string, Outcome> = new Map();

/**
 * Works out what's on screen: the open folder, or whatever was found by looking
 * through it and every folder inside it.
 */
export function useView(
  current: string | undefined,
  refreshes: number,
  { showOthers, maxSize }: Settings,
) {
  /** Missing when only looking at a folder. */
  const [panel, setPanel] = useState<Panel>();
  const asked =
    panel?.kind === 'search' && !isBlank(panel.query) ? panel.query : undefined;
  const matching = panel?.kind === 'duplicates' ? panel.query : undefined;
  const cleaning = panel?.kind === 'cleanUp' ? panel : undefined;
  const looking = asked ?? matching ?? cleaning;
  const opened = useFolder(
    current,
    refreshes,
    looking !== undefined,
    showOthers,
  );
  const search = useSearch(current, asked, refreshes, maxSize);
  const duplicates = useDuplicates(current, matching, refreshes);
  const { clutter, setKinds } = useClutter(current, cleaning);

  const { folder } = opened;
  let { problem } = opened;
  let emptyText = `There are no designs in this ${folder?.archive ? 'zip file' : 'folder'}.`;
  if (asked) {
    ({ problem } = search);
    emptyText = search.isSearching ? '' : 'No designs found.';
  }
  if (matching) {
    ({ problem } = duplicates);
    // The panel says if there are more to find.
    const isEmpty = duplicates.status === 'done' && !duplicates.hasMore;
    emptyText = isEmpty ? 'No duplicates found.' : '';
  }
  if (cleaning) ({ problem } = clutter);

  const { designs: found } = search;
  const { sets } = duplicates;
  const shown = useMemo((): Shown | undefined => {
    if (!folder || problem) return undefined;
    if (!looking)
      return { ...folder, others: folder.others ?? [], id: folder.path };
    // Nothing can be selected while cleaning up, so nothing can be deleted
    // without being seen.
    let designs: DesignFile[] = [];
    if (asked) designs = found;
    if (matching) designs = sets.flat();
    const id = `found ${JSON.stringify(looking)}`;
    return { id, folders: [], archives: [], designs, others: [] };
  }, [folder, problem, looking, asked, matching, found, sets]);

  const trail = folder?.trail ?? NO_TRAIL;
  const zip = folder?.archive;
  const realTrail = useMemo(() => {
    const end = trail.findIndex((item) => item.path === zip);
    return end < 0 ? trail : trail.slice(0, end);
  }, [trail, zip]);

  return {
    panel,
    setPanel,
    /** Missing if there's nothing to show, or a problem. */
    shown,
    problem,
    emptyText,
    /** What has been read since the folder was opened. */
    outcomes: looking ? NO_OUTCOMES : opened.outcomes,
    /** What's on screen comes from many folders, not just the open one. */
    isFromMany: looking !== undefined,
    /** The open folder and everything above it, even while searching it. */
    trail,
    /** Without any zip file, as the folder tree doesn't have those. */
    realTrail,
    /** The zip file that's open. Nothing in one can change, only be unzipped. */
    archive: (!problem && zip) || undefined,
    /** Missing until something has been asked for. */
    search: asked && search,
    /** Designs that match each other, if that's what is being shown. */
    sets: matching && sets,
    duplicates,
    clutter,
    setKinds,
  };
}

export type View = ReturnType<typeof useView>;
