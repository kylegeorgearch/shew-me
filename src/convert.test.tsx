import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

const A = { name: 'A', path: '/A' };

beforeEach(() => {
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(A));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.checkName)
    .mockReset()
    .mockImplementation(async (name) => {
      if (name.includes('?')) throw "Names can't include ?";
    });
  vi.mocked(api.undoNew)
    .mockReset()
    .mockImplementation(async (made) => ({
      deleted: made.map((item) => item.to),
      failed: [],
      cancelled: false,
    }));
  vi.mocked(api.openFolder).mockResolvedValue({
    path: '/A',
    trail: [A],
    folders: [{ name: 'More', path: '/A/More' }],
    archives: [],
    archive: null,
    designs: [
      design('/A/1.dst', ready({ hasColours: false })),
      design('/A/2.hus', ready()),
    ],
  });
  vi.mocked(api.convert)
    .mockReset()
    .mockResolvedValue({
      result: 'done',
      moved: [
        { from: '/A/1.dst', to: '/A/1.pes' },
        { from: '/A/2.hus', to: '/A/2.pes' },
      ],
      failed: [],
      cancelled: false,
      originals: { moved: [], failed: [], cancelled: false },
      newFolders: [],
    });
});

const button = (name: string) => screen.getByRole('button', { name });
const tile = (name: RegExp) => screen.findByRole('option', { name });

test('converts several designs, asks about names, and undoes it', async () => {
  vi.mocked(api.convert).mockResolvedValueOnce({
    result: 'clash',
    names: ['1.pes'],
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/1\.dst/));
  await user.keyboard('{Control>}');
  await user.click(await tile(/2\.hus/));
  await user.keyboard('{/Control}');
  await user.click(button('Convert…'));

  const dialog = screen.getByRole('dialog', {
    name: 'Save 2 designs as PES in…',
  });
  expect(dialog).toHaveTextContent('1 design didn’t come with any colours');
  await user.click(within(dialog).getByRole('button', { name: 'Save here' }));
  expect(api.convert).toHaveBeenLastCalledWith(
    ['/A/1.dst', '/A/2.hus'],
    '/A',
    null,
    undefined,
  );
  await user.click(await screen.findByRole('button', { name: /Keep both/ }));
  expect(vi.mocked(api.convert).mock.lastCall![3]).toBe('keepBoth');
  const status = screen.getByRole('status');
  expect(status).toHaveTextContent('Saved 2 PES files in “A”.');

  await user.click(button('Undo'));
  expect(api.undoNew).toHaveBeenCalledWith([
    { from: '/A/1.dst', to: '/A/1.pes' },
    { from: '/A/2.hus', to: '/A/2.pes' },
  ]);
  expect(status).toHaveTextContent('Undone: the PES files are now in the');
});

test('only converts designs', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/More/));
  expect(button('Convert…')).toBeDisabled();
  await user.click(await tile(/1\.dst/));
  expect(button('Convert…')).toBeEnabled();
});

const convertOne = async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/1\.dst/));
  await user.click(button('Convert…'));
  const dialog = within(screen.getByRole('dialog'));
  return { user, dialog };
};

test('moves the originals into a folder if asked, and undoes both', async () => {
  const made = [{ from: '/A/1.dst', to: '/A/1.pes' }];
  const moved = [{ from: '/A/1.dst', to: '/A/old/1.dst' }];
  vi.mocked(api.convert).mockResolvedValue({
    result: 'done',
    moved: made,
    failed: [],
    cancelled: false,
    originals: { moved, failed: [], cancelled: false },
    newFolders: ['/A/old'],
  });
  const { user, dialog } = await convertOne();
  expect(dialog.getByText(/originals stay as they are/)).toBeVisible();
  const option = dialog.getByRole('checkbox', { name: /Move the originals/ });
  expect(option).not.toBeChecked();
  await user.click(option);
  expect(dialog.getByText(/folder called “originals”/)).toBeVisible();

  const name = dialog.getByRole('textbox', { name: 'Folder name' });
  expect(name).toHaveValue('originals');
  const save = dialog.getByRole('button', { name: 'Save here' });
  await user.type(name, '?');
  expect(await dialog.findByText("Names can't include ?")).toBeVisible();
  expect(save).toBeDisabled();
  await user.clear(name);
  await user.type(name, 'old');
  await vi.waitFor(() => expect(save).toBeEnabled());
  await user.click(save);
  expect(vi.mocked(api.convert).mock.lastCall![2]).toBe('old');
  const status = screen.getByRole('status');
  expect(status).toHaveTextContent(
    'Saved 1 PES file in “A”, and moved the old file to “old”.',
  );

  // The original couldn't go back the first time, so its copy stays.
  const failed = [{ path: '/A/old/1.dst', message: 'it is in use' }];
  vi.mocked(api.undoConversion).mockResolvedValueOnce({
    putBack: { moved: [], failed, cancelled: false },
    removed: { deleted: [], failed: [], cancelled: false },
  });
  await user.click(button('Undo'));
  expect(status).toHaveTextContent('1 item couldn’t be put back.');
  vi.mocked(api.undoConversion).mockResolvedValueOnce({
    putBack: {
      moved: [{ from: '/A/old/1.dst', to: '/A/1.dst' }],
      failed: [],
      cancelled: false,
    },
    removed: { deleted: ['/A/1.pes'], failed: [], cancelled: false },
  });
  await user.click(button('Undo'));
  expect(api.undoConversion).toHaveBeenLastCalledWith(made, moved, ['/A/old']);
  expect(status).toHaveTextContent(
    'Undone: 1 original put back, and the PES file is now in the',
  );
  expect(button('Undo')).toBeDisabled();
});

test('can not move originals out of a zip file', async () => {
  vi.mocked(api.openFolder).mockResolvedValue({
    path: '/A/B.zip',
    trail: [A, { name: 'B.zip', path: '/A/B.zip' }],
    folders: [],
    archives: [],
    archive: '/A/B.zip',
    designs: [design('/A/B.zip/1.dst', ready())],
  });
  const { dialog } = await convertOne();
  expect(dialog.getByText(/inside a zip file, so the originals/)).toBeVisible();
  expect(dialog.queryByRole('checkbox')).not.toBeInTheDocument();
});
