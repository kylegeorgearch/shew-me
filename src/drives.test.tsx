import { act, render, screen, within } from '@testing-library/react';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

/** The letters of the drives that are plugged in. Each has a Roses folder. */
let drives: string[];
const drive = (letter: string): Folder => ({
  name: `Drive ${letter}`,
  path: `/${letter}`,
});
const isPluggedIn = (path: string) => drives.includes(path[1]!);

beforeEach(() => {
  vi.useFakeTimers();
  drives = ['C', 'E'];
  localStorage.setItem('lastFolder', '/E/Roses');
  vi.mocked(api.places).mockImplementation(async () =>
    places(...drives.map(drive)),
  );
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.isThere).mockImplementation(async (path) => isPluggedIn(path));
  vi.mocked(api.findElsewhere).mockImplementation(async (path) =>
    drives
      .filter((letter) => letter !== 'C')
      .map((letter) => ({
        ...drive(letter),
        path: `/${letter}${path.slice(2)}`,
      })),
  );
  vi.mocked(api.openFolder)
    .mockReset()
    .mockImplementation(async (path) =>
      isPluggedIn(path)
        ? {
            path,
            trail: [drive(path[1]!), { name: 'Roses', path }],
            folders: [],
            archives: [],
            archive: null,
            designs: [design(`${path}/1.pes`, ready())],
          }
        : // The app rejects with plain messages, not Error objects.
          // oxlint-disable-next-line prefer-promise-reject-errors
          Promise.reject('Its drive isn’t connected.'),
    );
});

afterEach(() => vi.useRealTimers());

const wait = (ms = 2500) => act(() => vi.advanceTimersByTimeAsync(ms));
const isShown = () => screen.queryByRole('option', { name: /1\.pes/ }) !== null;
const tree = () => within(screen.getByRole('navigation', { name: 'Folders' }));

test('notices a drive being unplugged and plugged back in', async () => {
  render(<App />);
  await wait();
  expect(isShown()).toBe(true);
  // Nothing has changed, so it isn't opened again.
  await wait(10_000);
  expect(api.openFolder).toHaveBeenCalledTimes(1);

  drives = ['C'];
  await wait();
  expect(isShown()).toBe(false);
  expect(screen.getByRole('alert')).toHaveTextContent('isn’t connected');
  expect(tree().queryByRole('button', { name: 'Drive E' })).toBeNull();
  await wait(10_000);
  expect(api.openFolder).toHaveBeenCalledTimes(2);

  drives = ['C', 'E'];
  await wait();
  expect(isShown()).toBe(true);
  expect(screen.queryByRole('alert')).toBeNull();
  expect(tree().getByRole('button', { name: 'Drive E' })).toBeVisible();
});

test('opens the last folder when its drive is plugged in later', async () => {
  drives = ['C'];
  render(<App />);
  await wait(100);
  expect(screen.getByRole('alert')).toBeVisible();
  drives = ['C', 'E'];
  await wait();
  expect(isShown()).toBe(true);
});

test('offers the same folder on a drive with a new letter', async () => {
  drives = ['C'];
  render(<App />);
  await wait();
  expect(screen.queryByRole('button', { name: 'Open it' })).toBeNull();

  drives = ['C', 'F'];
  await wait();
  expect(screen.getByRole('alert')).toHaveTextContent('Drive F');
  act(() => screen.getByRole('button', { name: 'Open it' }).click());
  await wait(100);
  expect(isShown()).toBe(true);
  expect(api.openFolder).toHaveBeenLastCalledWith(
    '/F/Roses',
    false,
    expect.any(Function),
  );
});

test('shows the other folders while a drive is slow to answer', async () => {
  localStorage.clear();
  const found = places(drive('C'));
  vi.mocked(api.places).mockResolvedValue({ ...found, isLooking: true });
  render(<App />);
  await wait(100);
  expect(tree().getByRole('button', { name: 'Drive C' })).toBeVisible();
  expect(tree().getByRole('status')).toHaveTextContent('Looking for drives…');

  // It wasn't there after all, so the folders haven't changed.
  vi.mocked(api.places).mockResolvedValue(found);
  await wait();
  expect(tree().queryByRole('status')).toBeNull();

  vi.mocked(api.places).mockResolvedValue(places(drive('C'), drive('Z')));
  await wait();
  expect(tree().getByRole('button', { name: 'Drive Z' })).toBeVisible();
});
