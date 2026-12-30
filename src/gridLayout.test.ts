import { expect, test } from 'vitest';
import {
  columnsIn,
  gridLayout,
  keepInPlace,
  moveSelection,
  rowOf,
  rowStarts,
  tileSize,
} from './gridLayout';

const TILE = tileSize(168);
const { width: TILE_WIDTH, height: TILE_HEIGHT } = TILE;

const layout = (columns: number, scrollTop: number, count: number) =>
  gridLayout(
    TILE_HEIGHT,
    TILE_HEIGHT * 3,
    scrollTop,
    rowStarts(count, columns),
    count,
  );

test('draws only the tiles near the visible area', () => {
  expect(columnsIn(TILE_WIDTH * 4, TILE)).toBe(4);
  expect(layout(4, 0, 5000)).toEqual({
    start: 0,
    end: 20,
    totalHeight: 1250 * TILE_HEIGHT,
  });
  expect(layout(4, TILE_HEIGHT * 100, 5000)).toMatchObject({
    start: 98 * 4,
    end: 105 * 4,
  });
});

test('copes with narrow windows, no items and scrolling past the end', () => {
  expect(columnsIn(50, TILE)).toBe(1);
  expect(layout(4, 0, 0)).toEqual({ start: 0, end: 0, totalHeight: 0 });
  expect(layout(1, 100_000, 3)).toMatchObject({ start: 3, end: 3 });
});

// Sets of 2, 6 and 3 designs, with space for 4 in a row.
const SETS = rowStarts(11, 4, (index) => [0, 2, 8].includes(index));

test('starts each group on a new row', () => {
  expect(SETS).toEqual([0, 2, 6, 8]);
  expect([0, 1, 2, 5, 6, 7, 8, 10].map((index) => rowOf(SETS, index))).toEqual([
    0, 0, 1, 1, 2, 2, 3, 3,
  ]);
});

const move = (key: string, index: number) =>
  moveSelection(key, index, rowStarts(10, 4), 10);

test('moves the selection with the keyboard', () => {
  expect(move('ArrowRight', 3)).toBe(4);
  expect(move('ArrowDown', 1)).toBe(5);
  expect(move('ArrowDown', 7)).toBe(9);
  expect(move('ArrowDown', 8)).toBe(9);
  expect(move('ArrowUp', 1)).toBe(1);
  expect(move('ArrowUp', 6)).toBe(2);
  expect(move('ArrowLeft', 0)).toBe(0);
  expect(move('ArrowRight', 9)).toBe(9);
  expect(move('End', 0)).toBe(9);
  expect(move('ArrowDown', -1)).toBe(0);
  expect(move('a', 0)).toBeUndefined();
});

const down = (index: number) => moveSelection('ArrowDown', index, SETS, 11);
const up = (index: number) => moveSelection('ArrowUp', index, SETS, 11);

test('moves between groups with the keyboard', () => {
  expect([down(1), down(5), down(7), down(8)]).toEqual([3, 7, 9, 10]);
  expect([up(10), up(5), up(3)]).toEqual([7, 1, 1]);
});

const rows = (columns: number, tileHeight = TILE_HEIGHT) => ({
  rows: rowStarts(5000, columns),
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
