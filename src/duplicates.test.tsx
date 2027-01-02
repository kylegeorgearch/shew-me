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
      onProgress({
        looked: { designs: 9, folders: 3, unopened: 0 },
        pictures: 0,
        totalPictures: 0,
      });
      return {
        stopped: false,
        sets: [named('rose'), named('tulip')],
        totals: { sets: 2, extra: 2, extraBytes: 2000 },
      };
    });
});

const button = (name: string) => screen.getByRole('button', { name });
const tiles = () =>
  screen
    .queryAllByRole('option', { name: /pes/ })
    .map((tile) => tile.title.split('\n')[0]);

const setBox = (set: number) =>
  screen.getByRole('checkbox', { name: `Set ${set} 2 designs` });
const selected = () =>
  screen
    .getAllByRole('option', { name: /pes/, selected: true })
    .map((tile) => tile.title.split('\n')[0]);

/** What it was last asked to match. */
const asked = () => vi.mocked(api.findDuplicates).mock.lastCall?.[1];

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
  expect(setBox(2)).not.toBeChecked();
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
  // Wide enough for two designs, but not for three.
  vi.spyOn(Element.prototype, 'clientWidth', 'get').mockReturnValue(740);
  await findDuplicates();
  const corners = screen
    .getAllByRole('option', { name: /pes/ })
    .map((tile) => tile.style.transform.match(/[\d.]+/g)!.map(Number))
    // A zero at the end is left out.
    .map(([left, top = 0]) => [left! > 200, top > 0]);
  expect(corners).toEqual([
    [false, false],
    [true, false],
    [false, true],
    [true, true],
  ]);
  vi.restoreAllMocks();
});

test('selects a whole set', async () => {
  const user = await findDuplicates();
  expect(button('Zip selected…')).toBeDisabled();
  await user.click(setBox(2));
  expect(selected()).toEqual(['tulip.pes', 'tulip.pes']);
  await user.click(setBox(1));
  expect(selected()).toHaveLength(4);
  await user.click(setBox(2));
  expect(selected()).toEqual(['rose.pes', 'rose.pes']);

  await user.click(screen.getAllByRole('option', { name: /tulip/ })[0]!);
  expect(selected()).toEqual(['tulip.pes']);
  expect(setBox(1)).not.toBeChecked();
  expect(setBox(2)).toBePartiallyChecked();
  await user.click(setBox(2));
  // The keyboard still works after using a tick box.
  await user.keyboard('{Delete}');
  expect(screen.getByRole('dialog')).toHaveTextContent(
    'You have selected every copy of 1 design.',
  );
});

test('moves a set, leaving the first unless asked not to', async () => {
  vi.mocked(api.transfer).mockReset().mockResolvedValue({
    result: 'done',
    moved: [],
    failed: [],
    cancelled: false,
  });
  const user = await findDuplicates();
  await user.click(setBox(2));
  await user.click(button('Move to…'));
  const dialog = within(
    screen.getByRole('dialog', { name: 'Move 1 design to…' }),
  );
  const keep = dialog.getByRole('checkbox', {
    name: 'Leave the first one, “tulip.pes”, where it is',
  });
  // The one that's moving is in a folder inside this one.
  expect(dialog.getByRole('button', { name: 'Move here' })).toBeEnabled();
  await user.click(keep);
  expect(
    screen.getByRole('dialog', { name: 'Move 2 designs to…' }),
  ).toBeVisible();
  await user.click(keep);
  await user.click(dialog.getByRole('button', { name: 'Move here' }));
  expect(api.transfer).toHaveBeenCalledWith(
    'move',
    ['/A/C/tulip.pes'],
    '/A',
    undefined,
  );
});

test('zips chosen sets, and undoes it', async () => {
  const zipped = ['rose', 'tulip'].map((name) => ({
    zip: `/A/duplicates/${name}.zip`,
    designs: [
      { from: `/A/B/${name}.pes`, inside: `B/${name}.pes`, modified: 1 },
    ],
    lists: [],
  }));
  vi.mocked(api.zipExtras).mockReset();
  vi.mocked(api.zipExtras).mockImplementation(async () => {
    files = ['/A/rose.pes', '/A/tulip.pes'];
    return { zipped, newFolder: '/A/duplicates', failed: [], cancelled: false };
  });
  vi.mocked(api.undoZipExtras)
    .mockResolvedValueOnce({
      putBack: ['/A/B/rose.pes'],
      failed: [{ path: '/A/C/tulip.pes', message: 'it is in use' }],
      cancelled: false,
      left: zipped.slice(1),
    })
    .mockResolvedValueOnce({
      putBack: ['/A/C/tulip.pes'],
      failed: [],
      cancelled: false,
      left: [],
    });
  const user = await findDuplicates();
  await user.click(setBox(1));
  await user.click(setBox(2));
  await user.click(button('Zip selected…'));
  const dialog = screen.getByRole('dialog', { name: 'Zip 2 designs?' });
  expect(dialog).toHaveTextContent(
    'This makes 2 zip files, one for each set, in a folder called “duplicates” in “A”.',
  );
  await user.click(within(dialog).getByRole('button', { name: 'Zip' }));
  expect(api.zipExtras).toHaveBeenCalledWith('/A', [
    { kept: ['/A/rose.pes'], designs: ['/A/B/rose.pes'] },
    { kept: ['/A/tulip.pes'], designs: ['/A/C/tulip.pes'] },
  ]);
  const status = screen.getByRole('status');
  expect(status).toHaveTextContent(
    'Put 2 designs into 2 zip files in “duplicates”.',
  );
  await vi.waitFor(() => expect(tiles()).toEqual([]));

  await user.click(button('Undo'));
  expect(api.undoZipExtras).toHaveBeenLastCalledWith(zipped, '/A/duplicates');
  expect(status).toHaveTextContent(
    'Undone: 1 design put back. 1 item couldn’t be put back. tulip.pes: it is in use.',
  );
  // What failed can be tried again.
  await user.click(button('Undo'));
  expect(vi.mocked(api.undoZipExtras).mock.lastCall![0]).toEqual(
    zipped.slice(1),
  );
  expect(button('Undo')).toBeDisabled();
});

test('zips only what is selected, for any way of matching', async () => {
  vi.mocked(api.zipExtras).mockReset().mockResolvedValue({
    zipped: [],
    newFolder: null,
    failed: [],
    cancelled: false,
  });
  const user = await findDuplicates();
  await user.selectOptions(
    screen.getByLabelText('Match'),
    'Same stitching, any colours',
  );
  await vi.waitFor(() => expect(tiles()).toHaveLength(4));
  const zip = () =>
    user.click(
      within(screen.getByRole('dialog')).getByRole('button', { name: 'Zip' }),
    );
  // One design from a set, so there's nothing to ask about keeping.
  await user.click(screen.getAllByRole('option', { name: /rose/ })[0]!);
  await user.click(button('Zip selected…'));
  expect(within(screen.getByRole('dialog')).queryByRole('checkbox')).toBeNull();
  await zip();
  expect(api.zipExtras).toHaveBeenLastCalledWith('/A', [
    { kept: ['/A/B/rose.pes'], designs: ['/A/rose.pes'] },
  ]);

  await user.click(setBox(2));
  await user.click(button('Zip selected…'));
  await user.click(
    screen.getByRole('checkbox', { name: /Leave the first one/ }),
  );
  await zip();
  expect(api.zipExtras).toHaveBeenLastCalledWith('/A', [
    { kept: [], designs: ['/A/tulip.pes', '/A/C/tulip.pes'] },
  ]);
});

test('says if there are more sets to find', async () => {
  vi.mocked(api.findDuplicates).mockResolvedValue({
    stopped: false,
    sets: [named('rose')],
    totals: { sets: 2, extra: 2, extraBytes: 2000 },
  });
  const user = userEvent.setup();
  render(<App />);
  await vi.waitFor(() => expect(button('Find duplicates')).toBeEnabled());
  await user.click(button('Find duplicates'));
  await user.click(
    await screen.findByRole('checkbox', { name: 'Set 1 2 designs' }),
  );
  await user.click(button('Zip selected…'));
  vi.mocked(api.zipExtras).mockImplementation(async () => {
    files = ['/A/rose.pes'];
    return { zipped: [], newFolder: null, failed: [], cancelled: false };
  });
  await user.click(button('Zip'));
  expect(
    await screen.findByText('0 sets left. Look again to find more.'),
  ).toBeVisible();
  expect(screen.queryByText('No duplicates found.')).toBeNull();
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

test('looks for designs that are a chosen number of stitches apart', async () => {
  const user = await findDuplicates();
  expect(screen.queryByRole('spinbutton')).toBeNull();
  await user.selectOptions(screen.getByLabelText('Match'), 'looks');
  expect(asked()).toEqual({ looks: { stitchesApart: 100 } });

  await screen.findByText(/Found 2 sets/);
  // It can match different designs, so they need checking first.
  expect(screen.queryByText('Select all but one of each')).toBeNull();
  const type = async (stitches: string) => {
    const box = screen.getByRole('spinbutton', { name: /Stitch counts/ });
    await user.clear(box);
    await user.type(box, `${stitches}{Enter}`);
  };
  await type('25');
  expect(asked()).toEqual({ looks: { stitchesApart: 25 } });
  await type('99999');
  expect(asked()).toEqual({ looks: { stitchesApart: 5000 } });
  const times = vi.mocked(api.findDuplicates).mock.calls.length;
  await type('');
  expect(screen.getByRole('spinbutton')).toHaveValue(5000);
  expect(api.findDuplicates).toHaveBeenCalledTimes(times);
});

test('says how comparing pictures is getting on', async () => {
  const user = await findDuplicates();
  vi.mocked(api.findDuplicates).mockImplementation(
    (_root, _sameness, onProgress) => {
      onProgress({
        looked: { designs: 9, folders: 3, unopened: 0 },
        pictures: 2,
        totalPictures: 1500,
      });
      return new Promise(() => {});
    },
  );
  await user.selectOptions(screen.getByLabelText('Match'), 'looks');
  await screen.findByText(/Comparing what they look like: 2 of 1,500…/);
  expect(button('Stop')).toBeEnabled();
});

test('says how far apart the stitch counts in a set are', async () => {
  const user = await findDuplicates();
  expect(screen.queryByText(/apart/)).toBeNull();
  vi.mocked(api.findDuplicates).mockResolvedValue({
    stopped: false,
    sets: [
      [
        design('/A/rose.pes', ready({ stitches: 1052 })),
        design('/A/B/rose.pes', ready({ stitches: 1000 })),
      ],
    ],
    totals: { sets: 1, extra: 1, extraBytes: 1000 },
  });
  await user.selectOptions(screen.getByLabelText('Match'), 'looks');
  await screen.findByText('52 stitches apart');
});

test('says where each design is when hovering over it', async () => {
  await findDuplicates();
  const titles = screen
    .getAllByRole('option', { name: /rose/ })
    .map((tile) => tile.title);
  expect(titles).toEqual(['rose.pes\nIn /A', 'rose.pes\nIn /A/B']);
});
