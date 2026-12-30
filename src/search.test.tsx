import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder } from './api';
import { App } from './App';
import { parentPath } from './format';
import { design, places, ready } from './testData';

vi.mock('./api');

const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});
const progress = { designs: 12, folders: 3, unopened: 0 };
const rose = design('/A/Roses/1.pes', ready());

beforeEach(() => {
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(folder('/A')));
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.openFolder)
    .mockReset()
    .mockImplementation(async (path) => ({
      path,
      trail: [folder('/A'), folder('/A/Roses')].filter((item) =>
        path.startsWith(item.path),
      ),
      folders: path === '/A' ? [folder('/A/Roses')] : [],
      archives: [],
      archive: null,
      designs: path === '/A' ? [design('/A/top.pes', ready())] : [rose],
    }));
  vi.mocked(api.findElsewhere).mockResolvedValue([]);
  vi.mocked(api.stopSearch).mockReset();
  vi.mocked(api.search)
    .mockReset()
    .mockImplementation(async (_path, _query, onFound) => {
      onFound({ designs: [rose], progress });
      return { hasMore: false };
    });
});

const tile = (name: RegExp) => screen.queryByRole('option', { name });
const lastQuery = () => vi.mocked(api.search).mock.lastCall![1];

async function openSearch() {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /top/ });
  await user.keyboard('{Control>}f{/Control}');
  return user;
}

test('searches the folders inside and shows where a design is', async () => {
  const user = await openSearch();
  // Nothing has been asked for yet.
  expect(tile(/top/)).toBeVisible();
  await user.type(screen.getByRole('searchbox'), 'rose');
  expect(await screen.findByRole('option', { name: /1\.pes/ })).toBeVisible();
  expect(tile(/top/)).toBeNull();
  expect(api.search).toHaveBeenCalledTimes(1);
  expect(vi.mocked(api.search).mock.lastCall![0]).toBe('/A');
  expect(lastQuery().words).toBe('rose');
  expect(screen.getByText('Looked at 12 designs in 3 folders.')).toBeVisible();
  // There's no one folder to put a new one in.
  expect(screen.getByRole('button', { name: 'New folder' })).toBeDisabled();

  await user.click(tile(/1\.pes/)!);
  const details = within(screen.getByRole('complementary'));
  expect(details.getByText('Roses')).toBeVisible();
  await user.click(details.getByRole('button', { name: 'Show in its folder' }));
  expect(screen.queryByRole('searchbox')).toBeNull();
  expect(vi.mocked(api.openFolder).mock.lastCall![0]).toBe('/A/Roses');
  expect(tile(/1\.pes/)).toHaveAttribute('aria-selected', 'true');
});

test('filters by stitches, colours and hoop', async () => {
  const user = await openSearch();
  await user.type(screen.getByLabelText('Most stitches'), '9000');
  await user.type(screen.getByLabelText('Fewest colours'), '2');
  await user.selectOptions(screen.getByLabelText('Fits hoop'), '100 × 100 mm');
  await vi.waitFor(() => expect(api.search).toHaveBeenCalled());
  expect(lastQuery()).toEqual({
    words: '',
    maxStitches: 9000,
    minColours: 2,
    hoop: [100, 100],
    maxSize: 1000,
  });
});

test('finds only broken designs', async () => {
  const user = await openSearch();
  await user.type(screen.getByLabelText('Most stitches'), '9');
  const broken = screen.getByRole('checkbox', { name: 'Only broken designs' });
  await user.click(broken);
  await vi.waitFor(() => expect(lastQuery().brokenOnly).toBe(true));
  // What a broken design says is in it can't be trusted.
  expect(screen.getByLabelText('Most stitches')).toBeDisabled();
  expect(screen.getByLabelText('Fits hoop')).toBeDisabled();
  await user.click(broken);
  await vi.waitFor(() => expect(lastQuery().brokenOnly).toBeUndefined());
  expect(screen.getByLabelText('Most stitches')).toBeEnabled();
});

test('can be stopped, closed and tried again', async () => {
  let finish: (report: { hasMore: boolean }) => void;
  vi.mocked(api.search).mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = resolve;
      }),
  );
  const user = await openSearch();
  await user.type(screen.getByRole('searchbox'), 'x');
  await user.click(await screen.findByRole('button', { name: 'Stop' }));
  expect(screen.getByText(/Searching…/)).toBeVisible();
  await vi.waitFor(() => expect(api.search).toHaveBeenCalled());
  await act(async () => finish({ hasMore: true }));
  expect(screen.getByText('No designs found.')).toBeVisible();
  expect(screen.getByText(/too many to show/)).toBeVisible();

  // Opens the folder again, which also stops anything still going on.
  await user.type(screen.getByRole('searchbox'), '{Escape}');
  expect(await screen.findByRole('option', { name: /top/ })).toBeVisible();
  expect(api.openFolder).toHaveBeenCalledTimes(2);
});

test('says why a search failed', async () => {
  vi.mocked(api.search).mockRejectedValue('The drive isn’t connected.');
  const user = await openSearch();
  await user.type(screen.getByRole('searchbox'), 'x');
  expect(await screen.findByRole('alert')).toHaveTextContent('isn’t connected');
});

test('finds the folder a file is in', () => {
  expect(parentPath('/a/b.pes')).toBe('/a');
  expect(parentPath('/b.pes')).toBe('/');
  expect(parentPath('E:\\b.pes')).toBe('E:\\');
  expect(parentPath('E:\\a\\b.pes')).toBe('E:\\a');
});
