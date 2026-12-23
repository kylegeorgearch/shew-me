import { useMemo, useState } from 'react';
import type { OpenFolder, Outcome } from './api';
import { DesignGrid } from './DesignGrid';
import { plural } from './format';
import { arrange, type SortKey } from './items';

interface ContentsProps {
  folder: OpenFolder;
  outcomes: ReadonlyMap<string, Outcome>;
  selected: string | undefined;
  onSelect: (path: string) => void;
  onOpenFolder: (path: string) => void;
}

/** The middle pane: everything in the open folder. */
export function Contents(props: ContentsProps) {
  const { folder, outcomes, selected, onSelect, onOpenFolder } = props;
  const [sortBy, setSortBy] = useState<SortKey>('name');
  const [isReversed, setReversed] = useState(false);
  const items = useMemo(
    () => arrange(folder.folders, folder.designs, outcomes, sortBy, isReversed),
    [folder, outcomes, sortBy, isReversed],
  );
  const total = folder.designs.length;
  const waiting = items.filter(
    (item) => item.kind === 'design' && item.outcome === null,
  ).length;

  return (
    <>
      <div className="contents-bar">
        <span>
          {plural(total, 'design')}
          {waiting > 0 && ` (${waiting.toLocaleString('en-GB')} still to read)`}
        </span>
        <label>
          Sort by{' '}
          <select
            value={sortBy}
            onChange={(event) => setSortBy(event.target.value as SortKey)}
          >
            <option value="name">Name</option>
            <option value="size">Design size</option>
            <option value="stitches">Stitches</option>
            <option value="colours">Colours</option>
          </select>
        </label>
        <button type="button" onClick={() => setReversed(!isReversed)}>
          {orderName(sortBy, isReversed)}
        </button>
      </div>
      {items.length === 0 ? (
        <p className="hint">There are no designs in this folder.</p>
      ) : (
        <DesignGrid
          // Start at the top of each folder.
          key={folder.path}
          items={items}
          selected={selected}
          onSelect={onSelect}
          onOpenFolder={onOpenFolder}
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
