import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { api } from './api';
import { noteViewed } from './viewed';

vi.mock('./api');

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test('saves what was viewed in batches, once a day for each design', () => {
  vi.setSystemTime(new Date(2026, 5, 1, 12));
  noteViewed(['1', '2']);
  noteViewed(['2', '3']);
  expect(api.viewed).not.toHaveBeenCalled();
  vi.advanceTimersByTime(10_000);
  expect(vi.mocked(api.viewed).mock.calls).toEqual([[['1', '2', '3']]]);

  noteViewed(['1', '3']);
  vi.advanceTimersByTime(10_000);
  expect(api.viewed).toHaveBeenCalledOnce();

  vi.setSystemTime(new Date(2026, 5, 2, 12));
  noteViewed(['1']);
  vi.advanceTimersByTime(10_000);
  expect(api.viewed).toHaveBeenLastCalledWith(['1']);
});
