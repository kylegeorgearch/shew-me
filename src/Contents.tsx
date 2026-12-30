import { useContext, useMemo, useState } from 'react';
import type { DesignFile, Outcome } from './api';
import { DesignGrid } from './DesignGrid';
import type { DropItems } from './dragging';
import { plural } from './format';
import { arrange, arrangeSets, type SortKey } from './items';
import {
  NOTHING_SELECTED,
  select,
  selectSet,
  type Selection,
} from './selection';
import { SettingsContext } from './SettingsContext';
import type { Shown } from './useView';
import { useZoom } from './useZoom';
import { ZoomButtons } from './ZoomButtons';

interface ContentsProps {
  shown: Shown;
  /** Nothing can be moved out of here. */
  isFixed?: boolean;
  /** Shows these instead, keeping each set together. */
  sets?: DesignFile[][] | undefined;
  /** What to say when there's nothing to show. */
  emptyText: string;
  outcomes: ReadonlyMap<string, Outcome>;
  selection: Selection;
  cutPaths: ReadonlySet<string>;
  onSelectionChange: (change: (old: Selection) => Selection) => void;
  onOpenFolder: (path: string) => void;
  onOpenFile: (path: string) => void;
  onDropItems: DropItems;
}

/** The middle pane: everything in the open folder. */
export function Contents(props: ContentsProps) {
  const { shown, isFixed, sets, outcomes, selection } = props;
  const { onSelectionChange } = props;
  const { maxSize } = useContext(SettingsContext);
  const zoom = useZoom();
  const [sortBy, setSortBy] = useState<SortKey>('name');
  const [isReversed, setReversed] = useState(false);
  const items = useMemo(
    () =>
      sets
        ? arrangeSets(sets, maxSize)
        : arrange(shown, outcomes, sortBy, isReversed, maxSize),
    [shown, sets, outcomes, sortBy, isReversed, maxSize],
  );
  const total = shown.designs.length;
  const waiting = items.filter(
    (item) => item.kind === 'design' && item.outcome === null,
  ).length;
  const chosen = items.filter((item) => selection.paths.has(item.path)).length;

  return (
    <>
      <div className="contents-bar">
        <span>
          {plural(total, 'design')}
          {shown.others.length > 0 &&
            ` and ${plural(shown.others.length, 'other file')}`}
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
                <option value="name">
                  {shown.path === undefined ? 'Folder' : 'Name'}
                </option>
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
        <ZoomButtons zoom={zoom} />
      </div>
      {items.length === 0 ? (
        <p className="hint">{props.emptyText}</p>
      ) : (
        <DesignGrid
          // Start at the top of each folder.
          key={shown.id}
          folderPath={shown.path}
          items={items}
          isFixed={isFixed ?? false}
          zoom={zoom}
          selection={selection}
          cutPaths={props.cutPaths}
          onSelect={(path, options) => {
            const order = items.map((item) => item.path);
            onSelectionChange((old) => select(old, order, path, options));
          }}
          onSelectSet={(set, isWanted) =>
            onSelectionChange((old) => selectSet(old, set, isWanted))
          }
          onSelectNone={() => onSelectionChange(() => NOTHING_SELECTED)}
          onOpenFolder={props.onOpenFolder}
          onOpenFile={props.onOpenFile}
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
