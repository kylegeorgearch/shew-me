import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder } from './api';
import { App } from './App';
import { fileSize } from './format';
import { design, places, ready } from './testData';

vi.mock('./api');

const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});

let files: string[];

const named = (name: string) =>
  files
    .filter((path) => path.includes(name))
    .map((path) => design(path, ready()));

beforeEach(() => {
  files = ['/A/rose.pes', '/A/B/rose.pes', '/A/tulip.pes', '/A/C/tulip.pes'];
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(folder('/A')));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    path,
    trail: [folder(path)],
    folders: [],
    archives: [],
    archive: null,
    designs: [],
  }));
  vi.mocked(api.whichExist).mockImplementation(async (paths) =>
    paths.filter((path) => files.includes(path)),
  );
  vi.mocked(api.delete).mockImplementation(async (paths) => {
    files = files.filter((path) => !paths.includes(path));
    return { deleted: paths, failed: [], cancelled: false };
  });
  vi.mocked(api.findDuplicates)
    .mockReset()
    .mockImplementation(async (_root, _sameness, onProgress) => {
      onProgress({ designs: 9, folders: 3, unopened: 0 });
      return {
        stopped: false,
        sets: [named('rose'), named('tulip')],
        totals: { sets: 2, extra: 2, extraBytes: 2000 },
      };
    });
});

const button = (name: string) => screen.getByRole('button', { name });
const tiles = () =>
  screen.queryAllByRole('option', { name: /pes/ }).map((tile) => tile.title);

async function findDuplicates() {
  const user = userEvent.setup();
  render(<App />);
  await vi.waitFor(() => expect(button('Find duplicates')).toBeEnabled());
  await user.click(button('Find duplicates'));
  await screen.findByText('Found 2 sets, with 2 extra copies using 2 KB.');
  return user;
}

test('deletes all but one of each', async () => {
  const user = await findDuplicates();
  expect(tiles()).toHaveLength(4);
  expect(screen.getAllByText('Set 2')).toHaveLength(2);
  expect(screen.getByText('In C')).toBeVisible();

  await user.click(button('Select all but one of each'));
  await user.click(button('Delete'));
  const dialog = within(screen.getByRole('dialog'));
  expect(dialog.queryByText(/every copy/)).toBeNull();
  await user.click(dialog.getByRole('button', { name: 'Delete' }));
  expect(files).toEqual(['/A/rose.pes', '/A/tulip.pes']);
  // What's left has no copies, and nothing was compared again.
  await vi.waitFor(() => expect(tiles()).toEqual([]));
  expect(screen.getByText('0 sets left.')).toBeVisible();
  expect(api.findDuplicates).toHaveBeenCalledTimes(1);
});

test('shows each set on its own row', async () => {
  // Wide enough for three designs.
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(700);
  await findDuplicates();
  const corners = screen
    .getAllByRole('option', { name: /pes/ })
    .map((tile) => tile.style.transform.match(/[\d.]+/g)!.map(Number))
    // A zero at the end is left out.
    .map(([left, top = 0]) => [left! > 0, top > 0]);
  expect(corners).toEqual([
    [false, false],
    [true, false],
    [false, true],
    [true, true],
  ]);
  vi.restoreAllMocks();
});

test('warns before deleting every copy', async () => {
  const user = await findDuplicates();
  const roses = screen.getAllByRole('option', { name: /rose/ });
  await user.click(roses[0]!);
  await user.keyboard('{Control>}');
  await user.click(roses[1]!);
  await user.keyboard('{/Control}{Delete}');
  expect(screen.getByRole('dialog')).toHaveTextContent(
    'You have selected every copy of 1 design.',
  );
});

test('only offers to select copies when they match exactly', async () => {
  const user = await findDuplicates();
  await user.selectOptions(
    screen.getByLabelText('Match'),
    'Same stitching, any colours',
  );
  expect(vi.mocked(api.findDuplicates).mock.lastCall![1]).toBe('stitching');
  await vi.waitFor(() => expect(tiles()).toHaveLength(4));
  expect(
    screen.queryByRole('button', { name: 'Select all but one of each' }),
  ).toBeNull();
  await user.click(button('Close duplicates'));
  expect(
    await screen.findByText('There are no designs in this folder.'),
  ).toBeVisible();
});

test('keeps what it found if the drive is unplugged', async () => {
  const user = await findDuplicates();
  files = [];
  vi.mocked(api.isThere).mockResolvedValue(false);
  await user.click(button('Refresh'));
  await vi.waitFor(() => expect(api.whichExist).toHaveBeenCalled());
  expect(tiles()).toHaveLength(4);
});

test('writes sizes in a sensible unit', () => {
  expect([500, 108_000, 5_000_000, 9e9].map(fileSize)).toEqual([
    '1 KB',
    '106 KB',
    '4.8 MB',
    '8.4 GB',
  ]);
});
