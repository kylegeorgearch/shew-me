import { useMemo, useState } from 'react';
import type { DesignFile, OpenFolder, Outcome } from './api';
import { DesignGrid } from './DesignGrid';
import type { DropItems } from './dragging';
import { plural } from './format';
import { arrange, arrangeSets, type SortKey } from './items';
import { NOTHING_SELECTED, select, type Selection } from './selection';

interface ContentsProps {
  folder: OpenFolder;
  /** The designs were found by searching, so they come from many folders. */
  isSearch?: boolean;
  /** Shows these instead, keeping each set together. */
  sets?: DesignFile[][] | undefined;
  /** What to say when there's nothing to show. */
  emptyText: string;
  outcomes: ReadonlyMap<string, Outcome>;
  selection: Selection;
  cutPaths: ReadonlySet<string>;
  onSelectionChange: (change: (old: Selection) => Selection) => void;
  onOpenFolder: (path: string) => void;
  onOpenDesign: (path: string) => void;
  onDropItems: DropItems;
}

/** The middle pane: everything in the open folder. */
export function Contents(props: ContentsProps) {
  const { folder, isSearch, sets, outcomes, selection } = props;
  const { onSelectionChange } = props;
  const [sortBy, setSortBy] = useState<SortKey>('name');
  const [isReversed, setReversed] = useState(false);
  const items = useMemo(
    () =>
      sets
        ? arrangeSets(sets)
        : arrange(
            folder.folders,
            folder.archives,
            folder.designs,
            outcomes,
            sortBy,
            isReversed,
          ),
    [folder, sets, outcomes, sortBy, isReversed],
  );
  const total = folder.designs.length;
  const waiting = items.filter(
    (item) => item.kind === 'design' && item.outcome === null,
  ).length;
  const chosen = items.filter((item) => selection.paths.has(item.path)).length;

  return (
    <>
      <div className="contents-bar">
        <span>
          {plural(total, 'design')}
          {chosen > 1 && `, ${chosen.toLocaleString('en-GB')} selected`}
          {waiting > 0 && ` (${waiting.toLocaleString('en-GB')} still to read)`}
        </span>
        {!sets && (
          <>
            <label>
              Sort by{' '}
              <select
                value={sortBy}
                onChange={(event) => setSortBy(event.target.value as SortKey)}
              >
                <option value="name">{isSearch ? 'Folder' : 'Name'}</option>
                <option value="size">Design size</option>
                <option value="stitches">Stitches</option>
                <option value="colours">Colours</option>
              </select>
            </label>
            <button type="button" onClick={() => setReversed(!isReversed)}>
              {orderName(sortBy, isReversed)}
            </button>
          </>
        )}
      </div>
      {items.length === 0 ? (
        <p className="hint">{props.emptyText}</p>
      ) : (
        <DesignGrid
          // Start at the top of each folder.
          key={folder.path}
          folderPath={folder.path}
          items={items}
          isFixed={folder.archive !== null}
          selection={selection}
          cutPaths={props.cutPaths}
          onSelect={(path, options) => {
            const order = items.map((item) => item.path);
            onSelectionChange((old) => select(old, order, path, options));
          }}
          onSelectNone={() => onSelectionChange(() => NOTHING_SELECTED)}
          onOpenFolder={props.onOpenFolder}
          onOpenDesign={props.onOpenDesign}
          onDropItems={props.onDropItems}
        />
      )}
    </>
  );
}

function orderName(sortBy: SortKey, isReversed: boolean) {
  if (sortBy === 'name') return isReversed ? 'Z to A' : 'A to Z';
  if (sortBy === 'size') return isReversed ? 'Largest first' : 'Smallest first';
  return isReversed ? 'Most first' : 'Fewest first';
}
