import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type ClutterKind } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

const A = { name: 'A', path: '/A' };

const kinds: ClutterKind[] = [
  { kind: 'thumbs.db', group: 'safe', count: 3, bytes: 3072 },
  { kind: 'url', group: 'safe', count: 1, bytes: 1024 },
  { kind: 'pdf', group: 'maybeWanted', count: 2, bytes: 4096 },
];

beforeEach(() => {
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(A));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.delete).mockReset();
  vi.mocked(api.openFolder).mockResolvedValue({
    path: '/A',
    trail: [A],
    folders: [],
    archives: [],
    archive: null,
    designs: [design('/A/1.pes', ready())],
  });
  vi.mocked(api.findClutter).mockResolvedValue({
    stopped: false,
    kinds,
    driveBytes: 1e12,
  });
  vi.mocked(api.clutterFiles).mockResolvedValue([
    { path: '/A/a.pdf', size: 1024 },
    { path: '/A/b.pdf', size: 3072 },
  ]);
  vi.mocked(api.cleanUp)
    .mockReset()
    .mockResolvedValue({
      count: 5,
      bytes: 5120,
      failed: [],
      cancelled: false,
      left: [{ ...kinds[2]!, count: 1, bytes: 3072 }],
    });
});

const start = async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  await user.click(screen.getByRole('button', { name: 'Clean up' }));
  await screen.findByText(/^Found 6 items/);
  return user;
};
const box = (name: string | RegExp) => screen.getByRole('checkbox', { name });

test('removes only what is ticked, apart from what is kept', async () => {
  const user = await start();
  expect(
    screen.getByRole('button', { name: 'Tick what should go' }),
  ).toBeDisabled();
  await user.click(box('All of these'));
  expect(box(/Thumbs\.db/)).toBeChecked();
  expect(box(/PDF documents/)).not.toBeChecked();

  await user.click(box(/PDF documents/));
  await user.click(screen.getByRole('button', { name: /Show PDF/ }));
  await user.click(box('/A/b.pdf'));
  await user.click(
    screen.getByRole('button', { name: 'Remove 5 items (5 KB)…' }),
  );
  const dialog = within(screen.getByRole('dialog'));
  expect(dialog.getByText('PDF documents (.pdf): 1')).toBeVisible();
  expect(dialog.queryByText(/too much/)).toBeNull();
  await user.click(dialog.getByRole('button', { name: /Move to the/ }));

  expect(api.cleanUp).toHaveBeenCalledWith(
    ['thumbs.db', 'url', 'pdf'],
    ['/A/b.pdf'],
  );
  expect(screen.getByRole('status')).toHaveTextContent('Moved 5 items (5 KB)');
  expect(screen.queryByText(/Thumbs\.db/)).toBeNull();
  expect(screen.getByText('1 file, 3 KB')).toBeVisible();
});

test('designs can not be deleted while they are out of sight', async () => {
  const user = await start();
  await user.keyboard('{Control>}a{/Control}{Delete}');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(screen.getByRole('button', { name: 'Delete' })).toBeDisabled();
  await user.click(screen.getByRole('button', { name: 'Close clean-up' }));
  expect(await screen.findByRole('option', { name: /1\.pes/ })).toBeVisible();
});

test('warns when it may be too much for the bin', async () => {
  vi.mocked(api.findClutter).mockResolvedValue({
    stopped: false,
    kinds,
    driveBytes: 10_000,
  });
  const user = await start();
  await user.click(box('All of these'));
  await user.click(screen.getByRole('button', { name: /^Remove 4 items/ }));
  expect(screen.getByText(/too much/)).toBeVisible();
});

test('lists folders that were emptied, without ticking them', async () => {
  const empty = {
    kind: 'empty folders',
    group: 'safe' as const,
    count: 1,
    bytes: 0,
  };
  vi.mocked(api.findClutter).mockImplementation(async (_path, onProgress) => {
    onProgress({
      folders: 2,
      files: 6,
      unopened: 0,
      programs: 0,
      isEmpty: true,
    });
    return { stopped: false, kinds: [...kinds, empty], driveBytes: 1e12 };
  });
  vi.mocked(api.cleanUp).mockResolvedValue({
    count: 7,
    bytes: 1024,
    failed: [],
    cancelled: false,
    left: [{ ...empty }],
  });
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  await user.click(screen.getByRole('button', { name: 'Clean up' }));
  await screen.findByText(/“A” itself has nothing useful in it/);
  await user.click(box('All of these'));
  await user.click(screen.getByRole('button', { name: 'Show Empty folders' }));
  await user.click(screen.getByRole('button', { name: /^Remove 5 items/ }));
  const dialog = within(screen.getByRole('dialog'));
  expect(dialog.getByText(/hidden files in them/)).toBeVisible();
  await user.click(dialog.getByRole('button', { name: /Move to the/ }));
  expect(box('Empty folders')).not.toBeChecked();
  // What was inside it has changed, so it's closed.
  expect(
    screen.getByRole('button', { name: 'Show Empty folders' }),
  ).toBeVisible();
});
