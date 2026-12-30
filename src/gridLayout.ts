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

/** How many tiles fit side by side. */
export function columnsIn(width: number, tile: TileSize) {
  return Math.max(1, Math.floor(width / tile.width));
}

/**
 * The index of the first tile in each row. `startsGroup` says which tiles have
 * to start a new row, even if there's space left in the one before.
 */
export function rowStarts(
  count: number,
  columns: number,
  startsGroup: (index: number) => boolean = () => false,
) {
  const rows: number[] = [];
  for (let index = 0; index < count; index += 1) {
    const last = rows.at(-1);
    if (last === undefined || index - last >= columns || startsGroup(index)) {
      rows.push(index);
    }
  }
  return rows;
}

/** Which row a tile is in. */
export function rowOf(rows: number[], index: number) {
  let [low, high] = [0, rows.length - 1];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (rows[middle]! <= index) low = middle;
    else high = middle - 1;
  }
  return low;
}

/** Works out which tiles to draw. Drawing only those keeps big folders fast. */
export function gridLayout(
  tileHeight: number,
  height: number,
  scrollTop: number,
  rows: number[],
  count: number,
) {
  const firstRow = Math.max(0, Math.floor(scrollTop / tileHeight) - SPARE_ROWS);
  const lastRow = Math.ceil((scrollTop + height) / tileHeight) + SPARE_ROWS;
  return {
    totalHeight: rows.length * tileHeight,
    start: rows[firstRow] ?? count,
    end: rows[lastRow] ?? count,
  };
}

/** Where an arrow key moves to, or undefined if the key does something else. */
export function moveSelection(
  key: string,
  index: number,
  rows: number[],
  count: number,
) {
  if (count === 0) return undefined;
  if (key === 'Home') return 0;
  if (key === 'End') return count - 1;
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(key)) {
    return undefined;
  }
  if (index < 0) return 0;
  if (key === 'ArrowLeft') return Math.max(0, index - 1);
  if (key === 'ArrowRight') return Math.min(count - 1, index + 1);
  const from = rowOf(rows, index);
  const to = from + (key === 'ArrowUp' ? -1 : 1);
  if (to < 0) return index;
  // Down from the last row, or to a shorter one, goes to the last tile there.
  const last = (rows[to + 1] ?? count) - 1;
  return Math.min(last, (rows[to] ?? count) + index - rows[from]!);
}

interface Rows {
  rows: number[];
  tileHeight: number;
}

/**
 * Where to scroll to when the rows or the size of the tiles change, so that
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
  const top = (index: number, { rows, tileHeight }: Rows) =>
    rowOf(rows, index) * tileHeight;
  const isOnScreen =
    selected >= 0 &&
    top(selected, before) + before.tileHeight > scrollTop &&
    top(selected, before) < scrollTop + height;
  const index = isOnScreen
    ? selected
    : (before.rows[Math.floor(scrollTop / before.tileHeight)] ?? 0);
  return Math.max(0, scrollTop + top(index, after) - top(index, before));
}
