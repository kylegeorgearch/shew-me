import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent,
  type HTMLAttributes,
  type KeyboardEvent,
  type MouseEvent,
} from 'react';
import { api } from './api';
import {
  startDragging,
  stopDragging,
  useDropTarget,
  type DropItems,
} from './dragging';
import {
  columnsIn,
  gridLayout,
  keepInPlace,
  moveSelection,
  rowOf,
  rowStarts,
  tileSize,
} from './gridLayout';
import { fileName, parentPath } from './format';
import { choose, startsSet, type Item } from './items';
import { SET_HEAD_WIDTH, SetHead } from './SetHead';
import { tileSideFor } from './Picture';
import type { SelectOptions, Selection } from './selection';
import { Tile } from './Tile';
import type { Zoom } from './useZoom';
import { noteViewed } from './viewed';

interface GridProps {
  /** The folder it's all in. Missing if it came from many folders. */
  folderPath: string | undefined;
  items: Item[];
  /** Nothing can be moved out of here. */
  isFixed: boolean;
  zoom: Zoom;
  selection: Selection;
  /** Folders and designs waiting to be pasted somewhere else. */
  cutPaths: ReadonlySet<string>;
  onSelect: (path: string, options?: SelectOptions) => void;
  onSelectSet: (paths: string[], isWanted: boolean) => void;
  onSelectNone: () => void;
  onOpenFolder: (path: string) => void;
  onOpenFile: (path: string) => void;
  onDropItems: DropItems;
}

const optionId = (index: number) => `item-${index}`;

export function DesignGrid(props: GridProps) {
  const { items, selection, cutPaths, onSelect, zoom } = props;
  const { onOpenFolder, onOpenFile } = props;
  const firstClick = useDoubleClick(onOpenFile);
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

  const tile = tileSize(zoom.height);
  const tileHeight = tile.height;
  const margin = startsSet(items, 0) ? SET_HEAD_WIDTH : 0;
  const columns = columnsIn(width - margin, tile);
  const columnWidth = (width - margin) / columns;
  const rows = rowStarts(items.length, columns, (index) =>
    startsSet(items, index),
  );
  const { totalHeight, start, end } = gridLayout(
    tileHeight,
    height,
    scrollTop,
    rows,
    items.length,
  );
  const selectedIndex = items.findIndex(
    (item) => item.path === selection.focus,
  );

  // Opening the details pane makes the grid narrower, for example.
  const lastRows = useRef({ columns, rows, tileHeight });
  useLayoutEffect(() => {
    const before = lastRows.current;
    const after = { columns, rows, tileHeight };
    lastRows.current = after;
    if (before.columns === columns && before.tileHeight === tileHeight) return;
    const element = scroller.current!;
    element.scrollTop = keepInPlace(
      scrollTop,
      height,
      selectedIndex,
      before,
      after,
    );
    // Now, not after the wrong tiles have been drawn.
    setScrollTop(element.scrollTop);
  }, [columns, rows, tileHeight, scrollTop, height, selectedIndex, lastRows]);

  // Show what was just selected, whether with the keyboard or because it was
  // created, renamed or moved here. Sorting doesn't scroll to it again.
  const lastShown = useRef<string>(undefined);
  useLayoutEffect(() => {
    if (selection.focus === lastShown.current) return;
    if (selectedIndex < 0 || height === 0) return;
    lastShown.current = selection.focus;
    const top = rowOf(rows, selectedIndex) * tileHeight;
    const element = scroller.current!;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + tileHeight > element.scrollTop + height) {
      element.scrollTop = top + tileHeight - height;
    }
  }, [selection.focus, selectedIndex, rows, tileHeight, height, lastShown]);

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

  // Only what can be seen, not the spare rows above and below.
  const onScreen = items
    .slice(
      rows[Math.floor(scrollTop / tileHeight)] ?? items.length,
      rows[Math.ceil((scrollTop + height) / tileHeight)],
    )
    .filter((item) => item.kind === 'design')
    .map((item) => item.path)
    .join('\n');
  useEffect(() => {
    if (!onScreen) return undefined;
    const timer = setTimeout(() => noteViewed(onScreen.split('\n')), 500);
    return () => clearTimeout(timer);
  }, [onScreen]);

  const onKeyDown = (event: KeyboardEvent) => {
    // Not when a set's tick box has the keyboard.
    if (event.target !== event.currentTarget) return;
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const item = items[selectedIndex];
    if (event.key === 'Enter' && item?.kind === 'folder') {
      onOpenFolder(item.path);
      return;
    }
    if (event.key === 'Enter' && item) {
      onOpenFile(item.path);
      return;
    }
    const next = moveSelection(event.key, selectedIndex, rows, items.length);
    if (next === undefined) return;
    event.preventDefault();
    onSelect(items[next]!.path, { extend: event.shiftKey });
  };

  // The usual pictures would be blurry.
  const side = zoom.isBigger ? tileSideFor(zoom.height) : undefined;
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
      style={{ '--picture': `${zoom.height}px` } as CSSProperties}
      onKeyDown={onKeyDown}
      onClick={(event) => {
        // Clicking a gap between tiles, not a tile.
        const clicked = (event.target as Element).closest('.tile, .set-head');
        if (!clicked) props.onSelectNone();
      }}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      <div
        className="grid-space"
        role="presentation"
        style={{ height: totalHeight }}
      >
        {items.slice(start, end).map((item, offset) => {
          const index = start + offset;
          return startsSet(items, index) ? (
            <SetHead
              key={`set ${item.path}`}
              items={items}
              index={index}
              top={rowOf(rows, index) * tileHeight}
              selected={selection.paths}
              onSelect={props.onSelectSet}
            />
          ) : null;
        })}
        {items.slice(start, end).map((item, offset) => {
          const index = start + offset;
          const row = rowOf(rows, index);
          const left = margin + (index - rows[row]!) * columnWidth;
          const isSelected = selection.paths.has(item.path);
          const attributes = {
            id: optionId(index),
            role: 'option',
            'aria-selected': isSelected,
            'aria-setsize': items.length,
            'aria-posinset': index + 1,
            style: {
              width: columnWidth,
              height: tileHeight,
              transform: `translate(${left}px, ${row * tileHeight}px)`,
            },
            onClick: (event: MouseEvent) => {
              const toggle = event.ctrlKey || event.metaKey;
              const extend = event.shiftKey;
              if (item.kind !== 'folder' && !toggle && !extend) {
                firstClick.current = item.path;
              }
              onSelect(item.path, { toggle, extend });
            },
          };
          const dragging = {
            draggable: !props.isFixed,
            onDragStart: (event: DragEvent) => {
              const dragged = isSelected
                ? items.filter(({ path }) => selection.paths.has(path))
                : [item];
              startDragging(event, choose(dragged), props.folderPath);
            },
            onDragEnd: stopDragging,
          };
          const isCut = cutPaths.has(item.path);
          if (item.kind === 'folder') {
            return (
              <FolderTile
                key={item.path}
                item={item}
                attributes={{ ...attributes, ...dragging }}
                isCut={isCut}
                onOpen={onOpenFolder}
                // Nothing can be put in a zip file.
                onDropItems={
                  props.isFixed || item.isArchive
                    ? undefined
                    : props.onDropItems
                }
              />
            );
          }
          return (
            <div
              key={item.path}
              {...attributes}
              {...dragging}
              className={isCut ? 'tile cut' : 'tile'}
              title={`${fileName(item.path)}\nIn ${parentPath(item.path)}`}
            >
              <Tile item={item} side={side} />
            </div>
          );
        })}
      </div>
    </div>
  );
}

/**
 * Opens whatever was under the first click of a double click. That click can
 * open the details pane, which moves something else under the second one.
 */
function useDoubleClick(onOpen: (path: string) => void) {
  const first = useRef<string>(undefined);
  useEffect(() => {
    const onClick = (event: globalThis.MouseEvent) => {
      if (event.detail <= 1) {
        // Set again if this turns out to be a click on a design.
        first.current = undefined;
        return;
      }
      if (first.current === undefined) return;
      event.preventDefault();
      event.stopPropagation();
      if (event.detail === 2) onOpen(first.current);
    };
    window.addEventListener('click', onClick, true);
    return () => window.removeEventListener('click', onClick, true);
  }, [onOpen, first]);
  return first;
}

interface FolderTileProps {
  item: Extract<Item, { kind: 'folder' }>;
  attributes: HTMLAttributes<HTMLDivElement>;
  isCut: boolean;
  onOpen: (path: string) => void;
  onDropItems: DropItems | undefined;
}

function FolderTile(props: FolderTileProps) {
  const { item, attributes, isCut, onOpen, onDropItems } = props;
  const { isOver, handlers } = useDropTarget(item.folder, onDropItems);
  return (
    <div
      {...attributes}
      {...handlers}
      className={['tile', isCut && 'cut', isOver && 'drop-here']
        .filter(Boolean)
        .join(' ')}
      title={item.path}
      onDoubleClick={() => onOpen(item.path)}
    >
      <Tile item={item} />
    </div>
  );
}
