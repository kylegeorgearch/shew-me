import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from 'react';
import { api } from './api';
import {
  gridLayout,
  keepInPlace,
  moveSelection,
  TILE_HEIGHT,
} from './gridLayout';
import type { Item } from './items';
import { Tile } from './Tile';

interface GridProps {
  items: Item[];
  selected: string | undefined;
  onSelect: (path: string) => void;
  onOpenFolder: (path: string) => void;
}

const optionId = (index: number) => `item-${index}`;

export function DesignGrid(props: GridProps) {
  const { items, selected, onSelect, onOpenFolder } = props;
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
  const selectedIndex = items.findIndex((item) => item.path === selected);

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
    onSelect(items[next]!.path);
    const top = Math.floor(next / columns) * TILE_HEIGHT;
    const element = scroller.current!;
    if (top < element.scrollTop) element.scrollTop = top;
    else if (top + TILE_HEIGHT > element.scrollTop + height) {
      element.scrollTop = top + TILE_HEIGHT - height;
    }
  };

  const isSelectedDrawn = selectedIndex >= start && selectedIndex < end;
  return (
    <div
      ref={scroller}
      className="grid"
      role="listbox"
      aria-label="Folders and designs"
      aria-activedescendant={
        isSelectedDrawn ? optionId(selectedIndex) : undefined
      }
      tabIndex={0}
      onKeyDown={onKeyDown}
      onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}
    >
      <div
        className="grid-space"
        role="presentation"
        style={{ height: layout.totalHeight }}
      >
        {items.slice(start, end).map((item, offset) => {
          const index = start + offset;
          return (
            <div
              key={item.path}
              id={optionId(index)}
              role="option"
              aria-selected={index === selectedIndex}
              aria-setsize={items.length}
              aria-posinset={index + 1}
              className="tile"
              title={item.kind === 'folder' ? item.path : item.design.name}
              style={{
                width: layout.columnWidth,
                height: TILE_HEIGHT,
                transform: `translate(${(index % columns) * layout.columnWidth}px, ${Math.floor(index / columns) * TILE_HEIGHT}px)`,
              }}
              onClick={() => onSelect(item.path)}
              onDoubleClick={() => {
                if (item.kind === 'folder') onOpenFolder(item.path);
              }}
            >
              <Tile item={item} />
            </div>
          );
        })}
      </div>
    </div>
  );
}
