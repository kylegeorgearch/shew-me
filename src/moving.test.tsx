import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type Report } from './api';
import { App } from './App';
import { design, ready } from './testData';

vi.mock('./api');

/** A small pretend disk. Folder "/A" starts with two designs, "/B" with none. */
let files: Set<string>;
const folder = (path: string): Folder => ({ name: path.slice(1), path });

function transfer(moves: { from: string; to: string }[]): Report {
  for (const { from, to } of moves) {
    files.delete(from);
    files.add(to);
  }
  return { moved: moves, failed: [] };
}

beforeEach(() => {
  files = new Set(['/A/1.pes', '/A/2.pes']);
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue([folder('/A'), folder('/B')]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    path,
    trail: [folder(path)],
    folders: [],
    designs: [...files]
      .filter((file) => file.startsWith(`${path}/`))
      .map((file) => design(file, ready())),
  }));
  vi.mocked(api.moveDesigns).mockImplementation(async (paths, to) => ({
    result: 'done',
    ...transfer(
      paths.map((from) => ({ from, to: `${to}/${from.split('/').at(-1)}` })),
    ),
  }));
  vi.mocked(api.undoMove).mockImplementation(async (moved) =>
    transfer(moved.map(({ from, to }) => ({ from: to, to: from }))),
  );
});

const button = (name: string) => screen.getByRole('button', { name });
const status = () => screen.getByRole('status');

async function moveOneToB(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('option', { name: /1\.pes/ }));
  await user.click(button('Cut'));
  await user.click(button('B'));
  await vi.waitFor(() => expect(button('Paste')).toBeEnabled());
  await user.click(button('Paste'));
}

test('cuts, pastes and undoes', async () => {
  const user = userEvent.setup();
  render(<App />);
  await moveOneToB(user);
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('Moved 1 design to “B”.'),
  );
  // Selected in its new place, so it's easy to find.
  expect(
    await screen.findByRole('option', { name: /1\.pes/, selected: true }),
  ).toBeVisible();
  expect(button('Paste')).toBeDisabled();

  await user.click(button('Undo'));
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('1 design put back'),
  );
  expect(files).toEqual(new Set(['/A/1.pes', '/A/2.pes']));
  expect(button('Undo')).toBeDisabled();
});

test('works with the usual keyboard shortcuts', async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /1\.pes/ });
  await user.keyboard('{Control>}ax{/Control}');
  expect(status()).toHaveTextContent('2 designs ready to move');
  await user.click(button('B'));
  await vi.waitFor(() => expect(button('Paste')).toBeEnabled());
  await user.keyboard('{Control>}v{/Control}');
  await vi.waitFor(() =>
    expect(files).toEqual(new Set(['/B/1.pes', '/B/2.pes'])),
  );
});

test('asks before moving when a name is taken', async () => {
  vi.mocked(api.moveDesigns).mockResolvedValueOnce({
    result: 'clash',
    names: ['1.pes'],
  });
  const user = userEvent.setup();
  render(<App />);
  await moveOneToB(user);
  const dialog = await screen.findByRole('dialog');
  expect(dialog).toHaveTextContent('1.pes');
  expect(files.has('/A/1.pes')).toBe(true);

  await user.click(screen.getByRole('button', { name: /Keep both/ }));
  expect(api.moveDesigns).toHaveBeenLastCalledWith(
    ['/A/1.pes'],
    '/B',
    'keepBoth',
  );
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('says what could not be moved, and why', async () => {
  vi.mocked(api.moveDesigns).mockResolvedValueOnce({
    result: 'done',
    moved: [],
    failed: [{ path: '/A/1.pes', message: 'the drive is full' }],
  });
  const user = userEvent.setup();
  render(<App />);
  await moveOneToB(user);
  await vi.waitFor(() =>
    expect(status()).toHaveTextContent('1.pes: the drive is full.'),
  );
  expect(button('Undo')).toBeDisabled();
});
