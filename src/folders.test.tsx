import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type FolderCount } from './api';
import { App } from './App';
import { places } from './testData';

vi.mock('./api');

/** Every folder on a pretend disk. */
let folders: string[];

const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});
const parentOf = (path: string) => path.replace(/\/[^/]*$/, '');
const inside = (path: string) =>
  folders.filter((item) => parentOf(item) === path).map(folder);

beforeEach(() => {
  folders = ['/A', '/A/Roses', '/A/Roses/Red', '/A/Roses/Red/Small', '/A/Ivy'];
  localStorage.setItem('lastFolder', '/A/Roses/Red');
  vi.mocked(api.places).mockResolvedValue(places(folder('/A')));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockImplementation(async (path) => inside(path));
  vi.mocked(api.openFolder).mockImplementation(async (path) => {
    if (!folders.includes(path)) throw new Error('This folder can’t be found.');
    const parts = path.split('/').slice(1);
    return {
      path,
      trail: parts.map((_, i) => folder(`/${parts.slice(0, i + 1).join('/')}`)),
      folders: inside(path),
      archives: [],
      archive: null,
      designs: [],
    };
  });
  vi.mocked(api.countDesigns)
    .mockReset()
    .mockResolvedValue({ designs: 0, archives: 0, unopened: 0 });
  vi.mocked(api.stopCounting).mockResolvedValue();
  vi.mocked(api.delete)
    .mockReset()
    .mockImplementation(async (paths) => {
      folders = folders.filter(
        (item) => !paths.some((path) => `${item}/`.startsWith(`${path}/`)),
      );
      return { deleted: paths, failed: [], cancelled: false };
    });
});

/** Renames a folder on the pretend disk. */
const move = (from: string, to: string) => {
  folders = folders.map((item) =>
    `${item}/`.startsWith(`${from}/`) ? to + item.slice(from.length) : item,
  );
  return { from, to };
};

const tree = () => within(screen.getByRole('navigation', { name: 'Folders' }));
const dialog = () => within(screen.getByRole('dialog'));
const current = () =>
  tree()
    .getAllByRole('button')
    .find((item) => item.getAttribute('aria-current') === 'page')?.textContent;

async function start() {
  const user = userEvent.setup();
  render(<App />);
  await vi.waitFor(() => expect(current()).toBe('Red'));
  return user;
}

test('deletes a folder from the tree, and leaves it if it was open', async () => {
  let report: ((count: FolderCount) => void) | undefined;
  let finish: ((count: FolderCount) => void) | undefined;
  vi.mocked(api.countDesigns).mockImplementation((_folders, onProgress) => {
    report = onProgress;
    return new Promise((resolve) => {
      finish = resolve;
    });
  });
  const user = await start();
  await user.pointer({
    keys: '[MouseRight]',
    target: tree().getByRole('button', { name: 'Roses' }),
  });
  await user.click(screen.getByRole('menuitem', { name: 'Delete…' }));
  expect(screen.queryByRole('menu')).toBeNull();
  expect(
    screen.getByRole('dialog', { name: 'Delete 1 folder?' }),
  ).toBeVisible();

  // Never says how many until it's sure.
  act(() => report!({ designs: 1200, archives: 0, unopened: 0 }));
  expect(
    dialog().getByText('Counting the designs… 1,200 so far.'),
  ).toBeVisible();
  const confirm = dialog().getByRole('button', { name: 'Delete' });
  expect(confirm).toBeDisabled();
  await act(async () => finish!({ designs: 1500, archives: 2, unopened: 1 }));
  expect(dialog().getByText('1,500 designs will be deleted.')).toBeVisible();
  expect(dialog().getByText(/2 zip files will go too/)).toBeVisible();
  expect(dialog().getByText(/1 folder couldn’t be opened/)).toBeVisible();

  await user.click(confirm);
  expect(api.delete).toHaveBeenCalledExactlyOnceWith(['/A/Roses']);
  // The open folder was inside it.
  await vi.waitFor(() => expect(current()).toBe('A'));
  expect(screen.getByRole('status')).toHaveTextContent(
    'Moved 1 folder to the Recycle Bin.',
  );
  expect(screen.queryByText(/can’t be found/)).toBeNull();
});

test('says when there are no designs, and can be cancelled', async () => {
  const user = await start();
  await user.click(tree().getByRole('button', { name: 'More for Ivy' }));
  await user.keyboard('{ArrowDown}{Enter}');
  expect(
    await dialog().findByText('No designs will be deleted.'),
  ).toBeVisible();
  await user.click(dialog().getByRole('button', { name: 'Cancel' }));
  expect(api.delete).not.toHaveBeenCalled();
  expect(api.stopCounting).toHaveBeenCalled();
});

test('the menu closes, and is missing where nothing can be done', async () => {
  const user = await start();
  expect(tree().queryByRole('button', { name: 'More for A' })).toBeNull();
  await user.pointer({
    keys: '[MouseRight]',
    target: tree().getByRole('button', { name: 'A' }),
  });
  expect(screen.queryByRole('menu')).toBeNull();

  await user.click(tree().getByRole('button', { name: 'More for Ivy' }));
  expect(screen.getByRole('menu', { name: 'Ivy' })).toBeVisible();
  await user.keyboard('{Delete}{Escape}');
  expect(screen.queryByRole('menu')).toBeNull();
  await user.click(tree().getByRole('button', { name: 'More for Ivy' }));
  await user.click(screen.getByRole('main'));
  expect(screen.queryByRole('menu')).toBeNull();
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('renames a folder above the open one, stays there, and undoes it', async () => {
  vi.mocked(api.rename).mockImplementation(async (path, name) =>
    move(path, `${parentOf(path)}/${name}`),
  );
  vi.mocked(api.undoMove).mockImplementation(async ([last]) => ({
    moved: [move(last!.to, last!.from)],
    failed: [],
    cancelled: false,
  }));
  const user = await start();
  await user.click(await screen.findByRole('button', { name: 'Expand Red' }));
  expect(await tree().findByRole('button', { name: 'Small' })).toBeVisible();
  // So there's somewhere to go back to.
  await user.click(tree().getByRole('button', { name: 'Small' }));
  await vi.waitFor(() => expect(current()).toBe('Small'));

  await user.click(tree().getByRole('button', { name: 'More for Roses' }));
  await user.click(screen.getByRole('menuitem', { name: 'Rename…' }));
  const input = screen.getByLabelText('Name');
  expect(input).toHaveValue('Roses');
  await user.clear(input);
  await user.type(input, 'Flowers{Enter}');
  expect(api.rename).toHaveBeenCalledWith('/A/Roses', 'Flowers');
  expect(await tree().findByRole('button', { name: 'Flowers' })).toBeVisible();
  await vi.waitFor(() => expect(current()).toBe('Small'));
  expect(tree().queryByRole('button', { name: 'Roses' })).toBeNull();
  expect(api.openFolder).toHaveBeenLastCalledWith(
    '/A/Flowers/Red/Small',
    expect.anything(),
    expect.anything(),
  );

  await user.click(screen.getByRole('button', { name: 'Back' }));
  await vi.waitFor(() => expect(current()).toBe('Red'));
  expect(screen.queryByText(/can’t be found/)).toBeNull();
  // Still open, though nothing inside it is being looked at.
  expect(tree().getByRole('button', { name: 'Small' })).toBeVisible();

  await user.click(screen.getByRole('button', { name: 'Undo' }));
  expect(await tree().findByRole('button', { name: 'Roses' })).toBeVisible();
  await vi.waitFor(() => expect(current()).toBe('Red'));
  expect(await tree().findByRole('button', { name: 'Small' })).toBeVisible();
});
