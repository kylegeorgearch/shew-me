import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api } from './api';
import { App } from './App';
import { readSettings, USUAL_SETTINGS } from './settings';
import { design, places, ready } from './testData';

vi.mock('./api');

const A = { name: 'A', path: '/A' };

beforeEach(() => {
  localStorage.clear();
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(A));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.openFile).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.rename).mockReset();
  vi.mocked(api.checkName)
    .mockReset()
    .mockImplementation(async (name) => {
      if (!name.trim()) throw 'Please type a name.';
    });
  vi.mocked(api.openFolder)
    .mockReset()
    .mockImplementation(async (_path, withOthers) => ({
      path: '/A',
      trail: [A],
      folders: [],
      archives: [],
      archive: null,
      designs: [design('/A/1.dst', ready()), design('/A/9.pes', ready())],
      ...(withOthers && {
        others: [
          { name: '1.pdf', path: '/A/1.pdf', size: 2048 },
          { name: '1.rgb', path: '/A/1.rgb', size: 10 },
        ],
      }),
    }));
});

const button = (name: string) => screen.getByRole('button', { name });
const openSettings = async (user: ReturnType<typeof userEvent.setup>) => {
  await user.click(button('Settings'));
  return within(screen.getByRole('dialog', { name: 'Settings' }));
};
const names = () =>
  within(screen.getByRole('listbox'))
    .getAllByRole('option')
    .map((option) => option.querySelector('.tile-name')?.textContent);

test('works with no folder open, and is remembered', async () => {
  localStorage.clear();
  const user = userEvent.setup();
  const { unmount } = render(<App />);
  let dialog = await openSettings(user);
  const move = /Move the originals/;
  expect(dialog.getByRole('checkbox', { name: move })).not.toBeChecked();
  await user.click(dialog.getByRole('checkbox', { name: move }));
  await user.click(dialog.getByRole('button', { name: 'Close' }));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

  unmount();
  render(<App />);
  dialog = await openSettings(user);
  expect(dialog.getByRole('checkbox', { name: move })).toBeChecked();
  await user.click(dialog.getByRole('button', { name: /original settings/ }));
  expect(dialog.getByRole('checkbox', { name: move })).not.toBeChecked();
  expect(readSettings()).toEqual(USUAL_SETTINGS);
});

test('sets how converting starts, without keeping a bad folder name', async () => {
  const user = userEvent.setup();
  render(<App />);
  let dialog = await openSettings(user);
  await user.click(dialog.getByRole('checkbox', { name: /Move the/ }));
  const name = dialog.getByRole('textbox', { name: /Folder name/ });
  await user.clear(name);
  await user.type(name, 'old');
  await vi.waitFor(() => expect(readSettings().originalsFolder).toBe('old'));
  await user.clear(name);
  const problem = await dialog.findByText(/Please type a name/);
  expect(problem).toHaveTextContent('It will stay as “old” for now.');
  expect(readSettings().originalsFolder).toBe('old');
  await user.click(dialog.getByRole('button', { name: 'Close' }));

  await user.click(await screen.findByRole('option', { name: /1\.dst/ }));
  await user.click(button('Convert…'));
  dialog = within(screen.getByRole('dialog'));
  expect(dialog.getByRole('checkbox', { name: /Move the/ })).toBeChecked();
  const once = dialog.getByRole('textbox', { name: 'Folder name' });
  expect(once).toHaveValue('old');
  // Changing it here is only for this time.
  await user.type(once, 'er');
  await user.click(dialog.getByRole('button', { name: 'Cancel' }));
  expect(readSettings().originalsFolder).toBe('old');
});

test('shows other files after the designs, as soon as it is chosen', async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.dst/ });
  expect(names()).toEqual(['1.dst', '9.pes']);
  const dialog = await openSettings(user);
  await user.click(dialog.getByRole('checkbox', { name: /aren’t designs/ }));
  await user.click(dialog.getByRole('button', { name: 'Close' }));
  const pdf = await screen.findByRole('option', { name: /1\.pdf/ });
  expect(names()).toEqual(['1.dst', '9.pes', '1.pdf', '1.rgb']);
  expect(pdf).toHaveTextContent('PDF document');
  expect(pdf).toHaveTextContent('2 KB');
  expect(screen.getByText('2 designs and 2 other files')).toBeVisible();

  await user.dblClick(pdf);
  expect(api.openFile).toHaveBeenCalledWith('/A/1.pdf');
  expect(button('Convert…')).toBeDisabled();
  expect(button('Delete')).toBeEnabled();
  await user.click(button('Rename'));
  const rename = within(screen.getByRole('dialog', { name: 'Rename file' }));
  expect(rename.getByRole('textbox')).toHaveValue('1');
  await user.click(rename.getByRole('button', { name: 'Cancel' }));

  vi.mocked(api.transfer).mockResolvedValue({
    result: 'done',
    moved: [
      {
        from: '/A/1.dst',
        to: '/B/1.dst',
        with: [{ from: '/A/1.rgb', to: '/B/1.rgb' }],
      },
    ],
    failed: [],
    cancelled: false,
  });
  await user.click(screen.getByRole('option', { name: /1\.dst/ }));
  await user.keyboard('{Control>}');
  await user.click(screen.getByRole('option', { name: /1\.rgb/ }));
  await user.keyboard('{/Control}');
  await user.click(button('Copy to…'));
  await user.click(button('Copy here'));
  expect(screen.getByRole('status')).toHaveTextContent('Copied 2 items to');
});

test.each([
  'not JSON',
  'null',
  '[1]',
  '{"showOthers":"yes","old":1}',
  '{"maxSize":-1,"units":"miles"}',
  '{"thumbnailLimit":-5,"removeFirst":"largest"}',
])('ignores damaged settings: %s', (saved) => {
  localStorage.setItem('settings', saved);
  expect(readSettings()).toEqual(USUAL_SETTINGS);
});

test('chooses how big a design can be', async () => {
  vi.mocked(api.openFolder).mockResolvedValue({
    path: '/A',
    trail: [A],
    folders: [],
    archives: [],
    archive: null,
    designs: [
      design('/A/border.pes', ready({ width: 11_549 })),
      design('/A/half.pes', ready({ truncated: true })),
      design('/A/small.pes', ready({ width: 9 })),
    ],
  });
  const user = userEvent.setup();
  render(<App />);
  const border = await screen.findByRole('option', { name: /border/ });
  expect(border).toHaveTextContent('Broken');
  expect(border).toHaveTextContent('Far too big');
  expect(screen.getByRole('option', { name: /half/ })).toHaveTextContent(
    'Broken: part is missing',
  );
  const sort = screen.getByRole('combobox', { name: 'Sort by' });
  await user.selectOptions(sort, 'Design size');
  expect(names()).toEqual(['small.pes', 'border.pes', 'half.pes']);

  const dialog = await openSettings(user);
  const size = dialog.getByRole('combobox', { name: 'Largest design size' });
  expect(size).toHaveDisplayValue('1000 mm');
  await user.selectOptions(size, 'No limit');
  await user.click(dialog.getByRole('button', { name: 'Close' }));
  expect(border).not.toHaveTextContent('Broken');
  expect(border).toHaveTextContent('1155 × 120 mm');
});

test('chooses what sizes are shown in', async () => {
  const user = userEvent.setup();
  render(<App />);
  const tile = await screen.findByRole('option', { name: /1.dst/ });
  expect(tile).toHaveTextContent('64 × 120 mm');
  await user.click(tile);
  const details = screen.getByRole('complementary');

  const dialog = await openSettings(user);
  const units = dialog.getByRole('combobox', { name: 'Show sizes in' });
  const largest = dialog.getByRole('combobox', { name: 'Largest design size' });
  await user.selectOptions(units, 'Centimetres');
  expect(tile).toHaveTextContent('6.4 × 12.0 cm');
  expect(details).toHaveTextContent('6.41 cm');
  expect(largest).toHaveDisplayValue('100 cm');
  await user.selectOptions(units, 'Inches');
  expect(tile).toHaveTextContent('2.52 × 4.72 in');
  expect(details).toHaveTextContent('2.52 in');
  expect(largest).toHaveDisplayValue('39.4 in');
  await user.click(dialog.getByRole('button', { name: 'Close' }));

  await user.keyboard('{Control>}f{/Control}');
  const hoop = screen.getByLabelText('Fits hoop');
  expect(within(hoop).getByText('5 × 7 in')).toHaveValue('130x180');
});

test('chooses how much space thumbnails use, and clears them', async () => {
  const megabyte = 1024 * 1024;
  vi.mocked(api.trimThumbnails).mockReset().mockResolvedValue(undefined);
  vi.mocked(api.thumbnailSpace).mockReset().mockResolvedValue(megabyte);
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  try {
    render(<App />);
    // Not straight away, so the first folder isn't held up.
    vi.advanceTimersByTime(5000);
    expect(api.trimThumbnails).not.toHaveBeenCalled();
    vi.advanceTimersByTime(6000);
    expect(api.trimThumbnails).toHaveBeenCalledExactlyOnceWith(
      1024 * megabyte,
      'leastRecentlyViewed',
    );

    const dialog = await openSettings(user);
    expect(await dialog.findByText('Using 1.0 MB now')).toBeVisible();
    const space = dialog.getByRole('combobox', { name: /^Space for/ });
    expect(space).toHaveDisplayValue('1 GB');
    await user.selectOptions(space, '250 MB');
    const first = dialog.getByRole('combobox', { name: /^When it’s full/ });
    await user.selectOptions(first, 'Oldest');
    vi.advanceTimersByTime(3000);
    expect(api.trimThumbnails).toHaveBeenCalledTimes(2);
    expect(api.trimThumbnails).toHaveBeenLastCalledWith(
      250 * megabyte,
      'oldest',
    );

    vi.mocked(api.thumbnailSpace).mockResolvedValue(0);
    const clear = dialog.getByRole('button', { name: 'Clear thumbnails' });
    expect(clear).toHaveAccessibleDescription(/designs aren’t touched/);
    await user.click(clear);
    expect(api.trimThumbnails).toHaveBeenLastCalledWith(0, 'oldest');
    expect(await dialog.findByText('Using 0 KB now')).toBeVisible();
    expect(clear).toBeDisabled();
  } finally {
    vi.useRealTimers();
  }
});
