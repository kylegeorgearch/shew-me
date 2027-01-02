import type {
  DesignFile,
  Folder,
  Move,
  OtherFile,
  Outcome,
  Summary,
} from './api';
import { findFault, type Fault } from './broken';

export type Item =
  | {
      kind: 'folder';
      path: string;
      folder: Folder;
      /** It's really a zip file. */
      isArchive?: boolean;
    }
  | { kind: 'file'; path: string; file: OtherFile }
  | {
      kind: 'design';
      path: string;
      design: DesignFile;
      outcome: Outcome | null;
      /** What's wrong with it, if it's broken. */
      fault: Fault | undefined;
      /** Which set of matching designs it's in, counting from 1. */
      set?: number | undefined;
    };

export type SortKey = 'name' | 'size' | 'stitches' | 'colours';

const measures: Record<
  Exclude<SortKey, 'name'>,
  (summary: Summary) => number
> = {
  size: (summary) => summary.width * summary.height,
  stitches: (summary) => summary.stitches,
  colours: (summary) => summary.colours.length,
};

interface ContentsOfFolder {
  folders: Folder[];
  archives: Folder[];
  designs: DesignFile[];
  others: OtherFile[];
}

/**
 * Folders first, then zip files, then designs in order, then other files. They arrive sorted by name, which
 * settles ties. Any that are broken or not read yet go last, whichever way
 * round the rest are.
 */
export function arrange(
  contents: ContentsOfFolder,
  outcomes: ReadonlyMap<string, Outcome>,
  sortBy: SortKey,
  isReversed: boolean,
  maxSize: number,
): Item[] {
  const { folders, archives, designs, others } = contents;
  const files = others.map((file) => ({
    kind: 'file' as const,
    path: file.path,
    file,
  }));
  if (sortBy === 'name' && isReversed) files.reverse();
  const items = designs.map((design) => {
    const outcome = outcomes.get(design.path) ?? design.outcome;
    const fault = findFault(outcome, maxSize);
    return {
      kind: 'design' as const,
      path: design.path,
      design,
      outcome,
      fault,
    };
  });
  if (sortBy === 'name') {
    if (isReversed) items.reverse();
  } else {
    const measure = ({ outcome, fault }: (typeof items)[number]) =>
      outcome?.status === 'ready' && !fault
        ? measures[sortBy](outcome.summary)
        : null;
    items.sort((a, b) => {
      const [x, y] = [measure(a), measure(b)];
      if (x === null || y === null)
        return Number(x === null) - Number(y === null);
      return isReversed ? y - x : x - y;
    });
  }
  return [
    ...folders.map((folder) => ({
      kind: 'folder' as const,
      path: folder.path,
      folder,
    })),
    ...archives.map((folder) => ({
      kind: 'folder' as const,
      path: folder.path,
      folder,
      isArchive: true,
    })),
    ...items,
    ...files,
  ];
}

/** Designs that match each other, kept together. */
export function arrangeSets(sets: DesignFile[][], maxSize: number): Item[] {
  return sets.flatMap((designs, index) =>
    designs.map((design) => ({
      kind: 'design' as const,
      path: design.path,
      design,
      outcome: design.outcome,
      fault: findFault(design.outcome, maxSize),
      set: index + 1,
    })),
  );
}

/** Whether an item is the first of a set of matching designs. */
export function startsSet(items: Item[], index: number) {
  const setOf = (item?: Item) =>
    item?.kind === 'design' ? item.set : undefined;
  const set = setOf(items[index]);
  return set !== undefined && set !== setOf(items[index - 1]);
}

/** The set of matching designs that starts here. */
export function setFrom(items: Item[], index: number) {
  let end = index + 1;
  while (end < items.length && !startsSet(items, end)) end += 1;
  return items.slice(index, end);
}

/** The most stitches between any two designs. */
export function stitchesApart(items: Item[]) {
  const stitches = items.flatMap((item) =>
    item.kind === 'design' && item.design.outcome?.status === 'ready'
      ? [item.design.outcome.summary.stitches]
      : [],
  );
  return stitches.length > 0
    ? Math.max(...stitches) - Math.min(...stitches)
    : 0;
}

/** Folders and designs the user has chosen to do something with. */
export interface Chosen {
  paths: string[];
  /** What to call one of them. */
  noun: 'design' | 'folder' | 'file' | 'item';
}

export function choose(items: Item[]): Chosen {
  const kinds = new Set(
    items.map((item) =>
      item.kind === 'folder' && item.isArchive ? 'item' : item.kind,
    ),
  );
  const [kind = 'item'] = kinds;
  return {
    paths: items.map((item) => item.path),
    noun: kinds.size === 1 ? kind : 'item',
  };
}

/** Whether a folder is one of these, or inside one, so they can't go there. */
export function isWithin(folder: string, paths: string[]) {
  return paths.some(
    (path) =>
      folder === path ||
      folder.startsWith(`${path}/`) ||
      folder.startsWith(`${path}\\`),
  );
}

/** Where something is now, if it or a folder it's in was moved or renamed. */
export function pathAfter(path: string, moves: Move[]) {
  const move = moves.find(({ from }) => isWithin(path, [from]));
  return move ? move.to + path.slice(move.from.length) : path;
}
