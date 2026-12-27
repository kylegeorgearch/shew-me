export interface TileSize {
  width: number;
  height: number;
}

/** The size of a tile whose picture is this tall. */
export function tileSize(pictureHeight: number): TileSize {
  // The name and details need the same space however big the picture is.
  return { width: pictureHeight + 40, height: pictureHeight + 118 };
}

/** Rows drawn beyond each edge, so scrolling doesn't show gaps. */
const SPARE_ROWS = 2;

/** Works out which tiles to draw. Drawing only those keeps big folders fast. */
export function gridLayout(
  tile: TileSize,
  width: number,
  height: number,
  scrollTop: number,
  count: number,
) {
  const columns = Math.max(1, Math.floor(width / tile.width));
  const rows = Math.ceil(count / columns);
  const firstRow = Math.max(
    0,
    Math.floor(scrollTop / tile.height) - SPARE_ROWS,
  );
  const lastRow = Math.min(
    rows,
    Math.ceil((scrollTop + height) / tile.height) + SPARE_ROWS,
  );
  return {
    columns,
    columnWidth: width / columns,
    totalHeight: rows * tile.height,
    start: Math.min(count, firstRow * columns),
    end: Math.min(count, lastRow * columns),
  };
}

/** Where an arrow key moves to, or undefined if the key does something else. */
export function moveSelection(
  key: string,
  index: number,
  columns: number,
  count: number,
) {
  if (count === 0) return undefined;
  const steps: Record<string, number> = {
    ArrowLeft: -1,
    ArrowRight: 1,
    ArrowUp: -columns,
    ArrowDown: columns,
  };
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  const step = steps[key];
  if (step === undefined) return undefined;
  if (index < 0) return 0;
  const next = index + step;
  // Down from the last full row goes to the last tile, not nowhere.
  if (next >= count) return key === 'ArrowDown' ? count - 1 : index;
  return next < 0 ? index : next;
}

interface Rows {
  columns: number;
  tileHeight: number;
}

/**
 * Where to scroll to when the columns or the size of the tiles change, so that
 * what the user is looking at stays put: the selected tile if it's on screen, or
 * else the first one that is.
 */
export function keepInPlace(
  scrollTop: number,
  height: number,
  selected: number,
  before: Rows,
  after: Rows,
) {
  const top = (index: number, { columns, tileHeight }: Rows) =>
    Math.floor(index / columns) * tileHeight;
  const isOnScreen =
    selected >= 0 &&
    top(selected, before) + before.tileHeight > scrollTop &&
    top(selected, before) < scrollTop + height;
  const index = isOnScreen
    ? selected
    : Math.floor(scrollTop / before.tileHeight) * before.columns;
  return Math.max(0, scrollTop + top(index, after) - top(index, before));
}
