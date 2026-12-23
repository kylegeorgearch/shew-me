import { expect, test } from 'vitest';
import {
  gridLayout,
  moveSelection,
  TILE_HEIGHT,
  TILE_WIDTH,
} from './gridLayout';

test('draws only the tiles near the visible area', () => {
  const layout = gridLayout(TILE_WIDTH * 4, TILE_HEIGHT * 3, 0, 5000);
  expect(layout).toMatchObject({ columns: 4, start: 0, end: 20 });
  expect(layout.totalHeight).toBe(1250 * TILE_HEIGHT);

  const middle = gridLayout(
    TILE_WIDTH * 4,
    TILE_HEIGHT * 3,
    TILE_HEIGHT * 100,
    5000,
  );
  expect(middle).toMatchObject({ start: 98 * 4, end: 105 * 4 });
});

test('copes with narrow windows, no items and scrolling past the end', () => {
  expect(gridLayout(50, 100, 0, 3).columns).toBe(1);
  expect(gridLayout(800, 600, 0, 0)).toMatchObject({ start: 0, end: 0 });
  const past = gridLayout(TILE_WIDTH, 600, 100_000, 3);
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
