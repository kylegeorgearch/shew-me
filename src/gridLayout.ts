export const TILE_WIDTH = 208;
export const TILE_HEIGHT = 286;

/** Rows drawn beyond each edge, so scrolling doesn't show gaps. */
const SPARE_ROWS = 2;

/** Works out which tiles to draw. Drawing only those keeps big folders fast. */
export function gridLayout(
  width: number,
  height: number,
  scrollTop: number,
  count: number,
) {
  const columns = Math.max(1, Math.floor(width / TILE_WIDTH));
  const rows = Math.ceil(count / columns);
  const firstRow = Math.max(
    0,
    Math.floor(scrollTop / TILE_HEIGHT) - SPARE_ROWS,
  );
  const lastRow = Math.min(
    rows,
    Math.ceil((scrollTop + height) / TILE_HEIGHT) + SPARE_ROWS,
  );
  return {
    columns,
    columnWidth: width / columns,
    totalHeight: rows * TILE_HEIGHT,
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
