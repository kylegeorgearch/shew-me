import { expect, test } from 'vitest';
import { gridLayout, keepInPlace, moveSelection, tileSize } from './gridLayout';

const TILE = tileSize(168);
const { width: TILE_WIDTH, height: TILE_HEIGHT } = TILE;

test('draws only the tiles near the visible area', () => {
  const layout = gridLayout(TILE, TILE_WIDTH * 4, TILE_HEIGHT * 3, 0, 5000);
  expect(layout).toMatchObject({ columns: 4, start: 0, end: 20 });
  expect(layout.totalHeight).toBe(1250 * TILE_HEIGHT);

  const middle = gridLayout(
    TILE,
    TILE_WIDTH * 4,
    TILE_HEIGHT * 3,
    TILE_HEIGHT * 100,
    5000,
  );
  expect(middle).toMatchObject({ start: 98 * 4, end: 105 * 4 });
});

test('copes with narrow windows, no items and scrolling past the end', () => {
  expect(gridLayout(TILE, 50, 100, 0, 3).columns).toBe(1);
  expect(gridLayout(TILE, 800, 600, 0, 0)).toMatchObject({ start: 0, end: 0 });
  const past = gridLayout(TILE, TILE_WIDTH, 600, 100_000, 3);
  expect(past.start).toBeLessThanOrEqual(past.end);
});

const move = (key: string, index: number) => moveSelection(key, index, 4, 10);

test('moves the selection with the keyboard', () => {
  expect(move('ArrowRight', 3)).toBe(4);
  expect(move('ArrowDown', 1)).toBe(5);
  expect(move('ArrowDown', 7)).toBe(9);
  expect(move('ArrowUp', 1)).toBe(1);
  expect(move('ArrowRight', 9)).toBe(9);
  expect(move('End', 0)).toBe(9);
  expect(move('ArrowDown', -1)).toBe(0);
  expect(move('a', 0)).toBeUndefined();
});

const rows = (columns: number, tileHeight = TILE_HEIGHT) => ({
  columns,
  tileHeight,
});

test('keeps tiles in place when the number of columns changes', () => {
  const height = TILE_HEIGHT * 3;
  // Tile 401 is in row 100 of 4 columns, or row 133 of 3.
  const scrollTop = TILE_HEIGHT * 99 + 10;
  expect(keepInPlace(scrollTop, height, 401, rows(4), rows(3))).toBe(
    scrollTop + TILE_HEIGHT * 33,
  );
  // Tile 0 is far away, so the first row on screen (tile 396) stays instead.
  expect(keepInPlace(scrollTop, height, 0, rows(4), rows(3))).toBe(
    scrollTop + TILE_HEIGHT * 33,
  );
  expect(keepInPlace(0, height, -1, rows(4), rows(3))).toBe(0);
});

test('keeps tiles in place when their size changes', () => {
  // Tile 401 is in row 100 of 4 columns, or row 200 of 2 taller ones.
  const scrollTop = 100 * 200 - 10;
  const bigger = keepInPlace(scrollTop, 600, 401, rows(4, 200), rows(2, 300));
  expect(bigger).toBe(200 * 300 - 10);
  expect(keepInPlace(bigger, 600, 401, rows(2, 300), rows(4, 200))).toBe(
    scrollTop,
  );
});
