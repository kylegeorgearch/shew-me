import type { DesignFile, Folder, OtherFile, Outcome, Summary } from './api';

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
 * settles ties. Any without details go last, whichever way round the rest are.
 */
export function arrange(
  contents: ContentsOfFolder,
  outcomes: ReadonlyMap<string, Outcome>,
  sortBy: SortKey,
  isReversed: boolean,
): Item[] {
  const { folders, archives, designs, others } = contents;
  const files = others.map((file) => ({
    kind: 'file' as const,
    path: file.path,
    file,
  }));
  if (sortBy === 'name' && isReversed) files.reverse();
  const items = designs.map((design) => ({
    kind: 'design' as const,
    path: design.path,
    design,
    outcome: outcomes.get(design.path) ?? design.outcome,
  }));
  if (sortBy === 'name') {
    if (isReversed) items.reverse();
  } else {
    const measure = ({ outcome }: (typeof items)[number]) =>
      outcome?.status === 'ready' ? measures[sortBy](outcome.summary) : null;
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
export function arrangeSets(sets: DesignFile[][]): Item[] {
  return sets.flatMap((designs, index) =>
    designs.map((design) => ({
      kind: 'design' as const,
      path: design.path,
      design,
      outcome: design.outcome,
      set: index + 1,
    })),
  );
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
export function isWithin(folder: string, { paths }: Chosen) {
  return paths.some(
    (path) =>
      folder === path ||
      folder.startsWith(`${path}/`) ||
      folder.startsWith(`${path}\\`),
  );
}
