import { expect, test } from 'vitest';
import { NOTHING_SELECTED, select } from './selection';

const order = ['a', 'b', 'c', 'd', 'e'];

test('selects one at a time by default', () => {
  const first = select(NOTHING_SELECTED, order, 'a');
  expect([...select(first, order, 'c').paths]).toEqual(['c']);
});

test('adds and removes with toggle', () => {
  const one = select(NOTHING_SELECTED, order, 'a');
  const two = select(one, order, 'c', { toggle: true });
  expect([...two.paths]).toEqual(['a', 'c']);
  expect([...select(two, order, 'a', { toggle: true }).paths]).toEqual(['c']);
});

test('selects a range in either direction from the same start', () => {
  const start = select(NOTHING_SELECTED, order, 'c');
  const down = select(start, order, 'e', { extend: true });
  expect([...down.paths]).toEqual(['c', 'd', 'e']);
  const up = select(down, order, 'b', { extend: true });
  expect([...up.paths]).toEqual(['b', 'c']);
});

test('extending with nothing selected selects one', () => {
  const only = select(NOTHING_SELECTED, order, 'b', { extend: true });
  expect([...only.paths]).toEqual(['b']);
});
