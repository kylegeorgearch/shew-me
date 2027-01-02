import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type Report, type TransferResult } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

/** A small pretend disk. Folder "/A" starts with two designs, "/B" with none. */
let files: Set<string>;
const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});

function transfer(moves: { from: string; to: string }[]): Report {
  for (const { from, to } of moves) {
    files.delete(from);
    files.add(to);
  }
  return { moved: moves, failed: [], cancelled: false };
}

beforeEach(() => {
  files = new Set(['/A/1.pes', '/A/2.pes']);
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(folder('/A'), folder('/B')));
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockImplementation(async (path) =>
    path === '/A' ? [folder('/A/C')] : [],
  );
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    path,
    trail: [folder(path)],
    folders: path === '/A' ? [folder('/A/C')] : [],
    archives: [],
    archive: null,
    designs: [...files]
      .filter((file) => file.startsWith(`${path}/`))
      .map((file) => design(file, ready())),
  }));
  vi.mocked(api.transfer)
    .mockReset()
    .mockImplementation(async (kind, paths, to) => {
      const moves = paths.map((from) => ({
        from,
        to: `${to}/${from.split('/').at(-1)}`,
      }));
      const report = transfer(moves);
      if (kind === 'copy') moves.forEach(({ from }) => files.add(from));
      return { result: 'done', ...report };
    });
  vi.mocked(api.undoCopy).mockImplementation(async (copied) => {
    copied.forEach(({ to }) => files.delete(to));
    return {
      moved: copied.map(({ from, to }) => ({ from: to, to: from })),
      failed: [],
      cancelled: false,
    };
  });
  vi.mocked(api.undoMove).mockImplementation(async (moved) =>
    transfer(moved.map(({ from, to }) => ({ from: to, to: from }))),
  );
});

const button = (name: string) => screen.getByRole('button', { name });
const status = () => screen.getByRole('status');
const START = ['/A/1.pes', '/A/2.pes'];

/** Uses the button to send design 1 to folder B. */
async function send(
  user: ReturnType<typeof userEvent.setup>,
  action: 'Copy' | 'Move',
) {
  await user.click(await screen.findByRole('option', { name: /1\.pes/ }));
  await user.click(button(`${action} to…`));
  const dialog = within(screen.getByRole('dialog'));
  await user.click(dialog.getByRole('button', { name: 'B' }));
  await user.click(dialog.getByRole('button', { name: `${action} here` }));
}

test('moves to a chosen folder, and undoes it', async () => {
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Move');
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Moved 1 design to “B”.'),
  );
  expect(files).toEqual(new Set(['/A/2.pes', '/B/1.pes']));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

  await user.click(button('Undo'));
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('1 design put back'),
  );
  expect(files).toEqual(new Set(START));
  expect(button('Undo')).toBeDisabled();
});

test('copies to a chosen folder, and undoes it', async () => {
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Copy');
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Copied 1 design to “B”.'),
  );
  expect(files).toEqual(new Set([...START, '/B/1.pes']));

  await user.click(button('Undo'));
  await vi.waitFor(() => expect(status()).toHaveTextContent('1 copy removed'));
  expect(files).toEqual(new Set(START));
});

test('starts at the current folder, and needs another when moving', async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  expect(button('Copy to…')).toBeDisabled();
  expect(button('Move to…')).toBeDisabled();

  await user.click(screen.getByRole('option', { name: /1\.pes/ }));
  await user.click(button('Move to…'));
  const dialog = within(screen.getByRole('dialog'));
  const here = dialog.getByRole('button', { name: 'A' });
  expect(here).toHaveAttribute('aria-current');
  expect(dialog.getByRole('button', { name: 'Collapse A' })).toBeVisible();
  expect(dialog.getByRole('button', { name: 'Move here' })).toBeDisabled();
  await user.click(dialog.getByRole('button', { name: 'B' }));
  expect(here).not.toHaveAttribute('aria-current');
  expect(dialog.getByRole('button', { name: 'Move here' })).toBeEnabled();
  await user.click(dialog.getByRole('button', { name: 'Cancel' }));

  await user.click(button('Copy to…'));
  expect(screen.getByText(/second copy in the same folder/)).toBeVisible();
  expect(button('Copy here')).toBeEnabled();
  expect(api.transfer).not.toHaveBeenCalled();
});

test('cuts and pastes with the usual keys', async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  await user.keyboard('{Control>}axv{/Control}');
  expect(status()).toHaveTextContent('3 items ready to move');
  // Pasting where they came from does nothing.
  expect(api.transfer).not.toHaveBeenCalled();

  await user.click(button('B'));
  await screen.findByText('There are no designs in this folder.');
  await user.keyboard('{Control>}v{/Control}');
  await vi.waitFor(() =>
    expect(files).toEqual(new Set(['/B/C', '/B/1.pes', '/B/2.pes'])),
  );
  // Selected in their new place, so they're easy to find.
  await vi.waitFor(() =>
    expect(
      screen.getAllByRole('option', { name: /pes/, selected: true }),
    ).toHaveLength(2),
  );
});

test('copies with the usual keys, as many times as needed', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole('option', { name: /1\.pes/ }));
  await user.keyboard('{Control>}cv{/Control}');
  await vi.waitFor(() => expect(status()).toHaveTextContent('to “A”.'));
  await user.click(button('B'));
  await screen.findByText('There are no designs in this folder.');
  await user.keyboard('{Control>}v{/Control}');
  await vi.waitFor(() => expect(status()).toHaveTextContent('to “B”.'));
  expect(api.transfer).toHaveBeenCalledTimes(2);
});

test('asks first when a name is taken', async () => {
  vi.mocked(api.transfer).mockResolvedValueOnce({
    result: 'clash',
    names: ['1.pes'],
  });
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Copy');
  expect(await screen.findByText('1.pes', { selector: 'li' })).toBeVisible();
  expect(button('Skip these and copy the rest')).toBeVisible();

  await user.click(screen.getByRole('button', { name: /Keep both/ }));
  expect(api.transfer).toHaveBeenLastCalledWith(
    'copy',
    ['/A/1.pes'],
    '/B',
    'keepBoth',
  );
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('says what could not be moved, and why', async () => {
  vi.mocked(api.transfer).mockResolvedValueOnce({
    result: 'done',
    moved: [],
    failed: [{ path: '/A/1.pes', message: 'the drive is full' }],
    cancelled: false,
  });
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Move');
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent(
      '1 item couldn’t be moved. 1.pes: the drive is full.',
    ),
  );
  expect(button('Undo')).toBeDisabled();
});

const choose = async (user: ReturnType<typeof userEvent.setup>, name: RegExp) =>
  user.click(await screen.findByRole('option', { name }));

test.each(['{Delete}', '{Backspace}', '{Meta>}{Backspace}{/Meta}'])(
  'asks before deleting with %s',
  async (keys) => {
    vi.mocked(api.delete).mockReset();
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole('option', { name: /1\.pes/ });
    // Nothing is selected yet.
    await user.keyboard(keys);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();

    await choose(user, /1\.pes/);
    await user.keyboard(keys);
    expect(
      screen.getByRole('dialog', { name: 'Delete 1 design?' }),
    ).toBeVisible();
    await user.click(button('Cancel'));
    expect(api.delete).not.toHaveBeenCalled();
  },
);

test('deletes, and undo explains instead of undoing something older', async () => {
  vi.mocked(api.delete)
    .mockReset()
    .mockImplementation(async (paths) => {
      paths.forEach((path) => files.delete(path));
      return { deleted: paths, failed: [], cancelled: false };
    });
  vi.mocked(api.undoMove).mockClear();
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Move');
  await vi.waitFor(() => expect(status()).toHaveTextContent('Moved 1 design'));

  await choose(user, /2\.pes/);
  await user.click(button('Delete'));
  await user.click(
    within(screen.getByRole('dialog')).getByRole('button', { name: 'Delete' }),
  );
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Moved 1 design to the Recycle Bin.'),
  );
  expect(files).toEqual(new Set(['/B/1.pes']));

  await user.click(button('Undo'));
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('restore them from'),
  );
  expect(api.undoMove).not.toHaveBeenCalled();
  await user.click(button('Undo'));
  await vi.waitFor(() => expect(status()).toHaveTextContent('put back'));
});

test('explains when a design cannot be deleted', async () => {
  vi.mocked(api.delete)
    .mockReset()
    .mockResolvedValue({
      deleted: [],
      failed: [{ path: '/A/1.pes', message: 'there is no bin' }],
      cancelled: false,
    });
  const user = userEvent.setup();
  render(<App />);
  await choose(user, /1\.pes/);
  await user.keyboard('{Delete}{Enter}');
  await vi.waitFor(() =>
    expect(status().textContent).toBe(
      '1 item couldn’t be deleted. 1.pes: there is no bin.',
    ),
  );
  expect(button('Undo')).toBeDisabled();
});

test('moves folders and designs together', async () => {
  const user = userEvent.setup();
  render(<App />);
  await choose(user, /C Folder/);
  await user.keyboard('{Control>}');
  await choose(user, /1\.pes/);
  await user.keyboard('{/Control}');

  await user.click(button('Move to…'));
  const dialog = within(
    screen.getByRole('dialog', { name: 'Move 2 items to…' }),
  );
  await user.click(await dialog.findByRole('button', { name: 'C' }));
  expect(dialog.getByText('A folder can’t go inside itself.')).toBeVisible();
  expect(dialog.getByRole('button', { name: 'Move here' })).toBeDisabled();
  await user.click(dialog.getByRole('button', { name: 'B' }));
  await user.click(dialog.getByRole('button', { name: 'Move here' }));
  expect(api.transfer).toHaveBeenCalledExactlyOnceWith(
    'move',
    ['/A/C', '/A/1.pes'],
    '/B',
    undefined,
  );
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Moved 2 items to “B”.'),
  );
});

test('copies a folder with the usual keys', async () => {
  const user = userEvent.setup();
  render(<App />);
  await choose(user, /C Folder/);
  await user.keyboard('{Control>}c{/Control}');
  expect(status()).toHaveTextContent('1 folder ready to copy');
  await user.click(button('B'));
  await screen.findByText('There are no designs in this folder.');
  await user.keyboard('{Control>}v{/Control}');
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Copied 1 folder to “B”.'),
  );
});

test('warns that deleting a folder deletes everything in it', async () => {
  vi.mocked(api.delete)
    .mockReset()
    .mockImplementation(async (paths) => ({
      deleted: paths,
      failed: [],
      cancelled: false,
    }));
  vi.mocked(api.countDesigns).mockResolvedValue({
    designs: 3,
    archives: 0,
    unopened: 0,
  });
  const warning = /Everything inside a folder will be deleted too/;
  const user = userEvent.setup();
  render(<App />);
  await choose(user, /1\.pes/);
  await user.click(button('Delete'));
  expect(screen.queryByText(warning)).not.toBeInTheDocument();
  await user.click(button('Cancel'));

  await user.keyboard('{Control>}');
  await choose(user, /C Folder/);
  await user.keyboard('{/Control}{Delete}');
  expect(screen.getByRole('dialog', { name: 'Delete 2 items?' })).toBeVisible();
  expect(screen.getByText(warning)).toBeVisible();
  // The one that was selected, and those in the folder.
  expect(await screen.findByText('4 designs will be deleted.')).toBeVisible();
  await user.keyboard('{Enter}');
  expect(api.delete).toHaveBeenCalledExactlyOnceWith(['/A/C', '/A/1.pes']);
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Moved 2 items to the Recycle Bin.'),
  );
  await user.click(button('Undo'));
  expect(status()).toHaveTextContent('To get deleted items back');
});

test('shows progress, and can be cancelled part-way', async () => {
  const waiting: ((result: TransferResult) => void)[] = [];
  vi.mocked(api.transfer).mockReturnValueOnce(
    new Promise((resolve) => {
      waiting.push(resolve);
    }),
  );
  vi.mocked(api.progress).mockResolvedValue({ done: 1200, total: 5000 });
  vi.mocked(api.cancel).mockReset().mockResolvedValue();
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  await user.keyboard('{Control>}a{/Control}');
  await user.click(button('Move to…'));
  const dialog = within(screen.getByRole('dialog'));
  await user.click(dialog.getByRole('button', { name: 'B' }));
  await user.click(dialog.getByRole('button', { name: 'Move here' }));

  expect(await screen.findByText('1,200 of 5,000 files')).toBeVisible();
  expect(screen.getByRole('progressbar')).toHaveValue(1200);
  expect(button('Move to…')).toBeDisabled();
  await user.click(button('Cancel'));
  expect(api.cancel).toHaveBeenCalledOnce();
  expect(screen.getByText('Cancelling…')).toBeVisible();

  const moves = [{ from: '/A/1.pes', to: '/B/1.pes' }];
  waiting[0]!({ result: 'done', ...transfer(moves), cancelled: true });
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Cancelled. Moved 1 item to “B”.'),
  );
  expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
  // What had already moved can still be put back.
  await user.click(button('Undo'));
  await vi.waitFor(() => expect(files).toEqual(new Set(START)));
});

/** Ends the pretend move. */
let finish: () => void;

const close = () =>
  act(() => vi.mocked(api.onCloseBlocked).mock.lastCall![0]());

test('asks before closing while files are being moved', async () => {
  vi.mocked(api.transfer).mockImplementation(
    () =>
      new Promise((resolve) => {
        finish = () => resolve({ result: 'done', ...transfer([]) });
      }),
  );
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Move');
  close();
  await user.click(button('Keep going'));
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(api.stopAndClose).not.toHaveBeenCalled();

  close();
  await user.click(button('Stop and close'));
  expect(api.stopAndClose).toHaveBeenCalledTimes(1);
  expect(button('Stopping…')).toBeDisabled();

  // It goes away if there's nothing left to stop.
  await act(async () => finish());
  expect(screen.queryByRole('dialog')).toBeNull();
});

test('messages go away after opening another folder, but undo still works', async () => {
  const user = userEvent.setup();
  render(<App />);
  await send(user, 'Move');
  await vi.waitFor(() => expect(status()).toHaveTextContent('Moved 1 design'));
  const tree = within(screen.getByRole('navigation', { name: 'Folders' }));
  await user.click(tree.getByRole('button', { name: 'B' }));
  expect(status()).toBeEmptyDOMElement();

  await user.click(button('Undo'));
  await vi.waitFor(() => expect(status()).toHaveTextContent('put back'));
  await user.click(button('Back'));
  expect(status()).toBeEmptyDOMElement();
  expect(files).toEqual(new Set(START));
});

test('messages stay while something is still going on', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole('option', { name: /1\.pes/ }));
  await user.keyboard('{Control>}x{/Control}');
  const tree = within(screen.getByRole('navigation', { name: 'Folders' }));
  await user.click(tree.getByRole('button', { name: 'B' }));
  expect(status()).toHaveTextContent('1 design ready to move');

  let arrive: (() => void) | undefined;
  vi.mocked(api.transfer).mockImplementation(
    (_kind, paths) =>
      new Promise((resolve) => {
        arrive = () =>
          resolve({
            result: 'done',
            ...transfer([{ from: paths[0]!, to: '/B/1.pes' }]),
          });
      }),
  );
  await vi.waitFor(() => expect(button('New folder')).toBeEnabled());
  await user.keyboard('{Control>}v{/Control}');
  expect(status()).toHaveTextContent('Moving…');
  await user.click(tree.getByRole('button', { name: 'A' }));
  expect(status()).toHaveTextContent('Moving…');
  await act(async () => arrive!());
  expect(status()).toHaveTextContent('Moved 1 design to “B”.');
});
