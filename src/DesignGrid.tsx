import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type HTMLAttributes,
  type KeyboardEvent,
  type MouseEvent,
} from 'react';
import { api } from './api';
import {
  startDragging,
  stopDragging,
  useDropTarget,
  type DropDesigns,
} from './dragging';
import {
  gridLayout,
  keepInPlace,
  moveSelection,
  TILE_HEIGHT,
} from './gridLayout';
import type { Item } from './items';
import type { SelectOptions, Selection } from './selection';
import { Tile } from './Tile';

interface GridProps {
  folderPath: string;
  items: Item[];
  selection: Selection;
  /** Designs waiting to be pasted somewhere else. */
  cutPaths: ReadonlySet<string>;
  onSelect: (path: string, options?: SelectOptions) => void;
  onSelectNone: () => void;
  onOpenFolder: (path: string) => void;
  onDropDesigns: DropDesigns;
}

const optionId = (index: number) => `item-${index}`;

export function DesignGrid(props: GridProps) {
  const { items, selection, cutPaths, onSelect, onOpenFolder } = props;
  const scroller = useRef<HTMLDivElement>(null);
  const [{ width, height }, setSize] = useState({ width: 0, height: 0 });
  const [scrollTop, setScrollTop] = useState(0);

  useLayoutEffect(() => {
    const element = scroller.current!;
    const measure = () =>
      setSize({ width: element.clientWidth, height: element.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const layout = gridLayout(width, height, scrollTop, items.length);
  const { columns, start, end } = layout;
  const selectedIndex = items.findIndex(
    (item) => item.path === selection.focus,
  );

  // Opening the details pane makes the grid narrower, for example.
  const lastColumns = useRef(columns);
  useLayoutEffect(() => {
    const before = lastColumns.current;
    if (before === columns) return;
    lastColumns.current = columns;
    scroller.current!.scrollTop = keepInPlace(
      scrollTop,
      height,
      selectedIndex,
      before,
      columns,
    );
  }, [columns, scrollTop, height, selectedIndex, lastColumns]);

  // Show what was just selected, whether with the keyboard or because it was
  // created, renamed or moved here. Sorting doesn't scroll to it again.
  const lastShown = useRef<string>(undefined);
  useLayoutEffect(() => {
    if (selection.focus === lastShown.current) return;
    if (selectedIndex < 0 || height === 0) return;
    lastShown.current = selection.focus;
    const top = Math.floor(selectedIndex / columns) * TILE_HEIGHT;
    const element = scroller.current!;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + TILE_HEIGHT > element.scrollTop + height) {
      element.scrollTop = top + TILE_HEIGHT - height;
    }
  }, [selection.focus, selectedIndex, columns, height, lastShown]);

  const unread = items
    .slice(start, end)
    .filter((item) => item.kind === 'design' && item.outcome === null)
    .map((item) => item.path)
    .join('\n');
  useEffect(() => {
    if (!unread) return undefined;
    // Wait for a pause, so fast scrolling doesn't ask for everything it passes.
    const timer = setTimeout(() => {
      void api.prioritise(unread.split('\n'));
    }, 60);
    return () => clearTimeout(timer);
  }, [unread]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const item = items[selectedIndex];
    if (event.key === 'Enter' && item?.kind === 'folder') {
      onOpenFolder(item.path);
      return;
    }
    const next = moveSelection(event.key, selectedIndex, columns, items.length);
    if (next === undefined) return;
    event.preventDefault();
    onSelect(items[next]!.path, { extend: event.shiftKey });
  };

  const isSelectedDrawn = selectedIndex >= start && selectedIndex < end;
  return (
    <div
      ref={scroller}
      className="grid"
      role="listbox"
      aria-label="Folders and designs"
      aria-multiselectable="true"
      aria-activedescendant={
        isSelectedDrawn ? optionId(selectedIndex) : undefined
      }
      tabIndex={0}
      onKeyDown={onKeyDown}
      onClick={(event) => {
        // Clicking a gap between tiles, not a tile.
        const tile = (event.target as Element).closest('.tile');
        if (!tile) props.onSelectNone();
      }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      <div
        className="grid-space"
        role="presentation"
        style={{ height: layout.totalHeight }}
      >
        {items.slice(start, end).map((item, offset) => {
          const index = start + offset;
          const isSelected = selection.paths.has(item.path);
          const attributes = {
            id: optionId(index),
            role: 'option',
            'aria-selected': isSelected,
            'aria-setsize': items.length,
            'aria-posinset': index + 1,
            style: {
              width: layout.columnWidth,
              height: TILE_HEIGHT,
              transform: `translate(${(index % columns) * layout.columnWidth}px, ${Math.floor(index / columns) * TILE_HEIGHT}px)`,
            },
            onClick: (event: MouseEvent) =>
              onSelect(item.path, {
                toggle: event.ctrlKey || event.metaKey,
                extend: event.shiftKey,
              }),
          };
          if (item.kind === 'folder') {
            return (
              <FolderTile
                key={item.path}
                item={item}
                attributes={attributes}
                onOpen={onOpenFolder}
                onDropDesigns={props.onDropDesigns}
              />
            );
          }
          return (
            <div
              key={item.path}
              {...attributes}
              className={cutPaths.has(item.path) ? 'tile cut' : 'tile'}
              title={item.design.name}
              draggable
              onDragStart={(event) => {
                const chosen = isSelected
                  ? items.filter(
                      ({ kind, path }) =>
                        kind === 'design' && selection.paths.has(path),
                    )
                  : [item];
                const paths = chosen.map(({ path }) => path);
                startDragging(event, paths, props.folderPath);
              }}
              onDragEnd={stopDragging}
            >
              <Tile item={item} />
            </div>
          );
        })}
      </div>
    </div>
  );
}

interface FolderTileProps {
  item: Extract<Item, { kind: 'folder' }>;
  attributes: HTMLAttributes<HTMLDivElement>;
  onOpen: (path: string) => void;
  onDropDesigns: DropDesigns;
}

function FolderTile(props: FolderTileProps) {
  const { item, attributes, onOpen, onDropDesigns } = props;
  const { isOver, handlers } = useDropTarget(item.folder, onDropDesigns);
  return (
    <div
      {...attributes}
      {...handlers}
      className={isOver ? 'tile drop-here' : 'tile'}
      title={item.path}
      onDoubleClick={() => onOpen(item.path)}
    >
      <Tile item={item} />
    </div>
  );
}
