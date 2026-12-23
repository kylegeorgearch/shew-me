import type { DesignFile, Folder, Outcome, Summary } from './api';

export type Item =
  | { kind: 'folder'; path: string; folder: Folder }
  | {
      kind: 'design';
      path: string;
      design: DesignFile;
      outcome: Outcome | null;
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

/**
 * Folders first, then designs in order. Designs arrive sorted by name, which
 * settles ties. Any without details go last, whichever way round the rest are.
 */
export function arrange(
  folders: Folder[],
  designs: DesignFile[],
  outcomes: ReadonlyMap<string, Outcome>,
  sortBy: SortKey,
  isReversed: boolean,
): Item[] {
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
    ...items,
  ];
}
