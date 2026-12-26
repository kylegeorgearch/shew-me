import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type TransferResult } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});
const ZIP = '/A/Roses.zip';

const unzipped = (...names: string[]): TransferResult => ({
  result: 'done',
  moved: names.map((name) => ({ from: ZIP, to: `/A/${name}` })),
  failed: [],
  cancelled: false,
});

beforeEach(() => {
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places(folder('/A')));
  vi.mocked(api.isThere).mockResolvedValue(true);
  vi.mocked(api.withoutSubfolders).mockResolvedValue([]);
  vi.mocked(api.subfolders).mockResolvedValue([]);
  vi.mocked(api.undoNew)
    .mockReset()
    .mockImplementation(async (made) => ({
      deleted: made.map((item) => item.to),
      failed: [],
      cancelled: false,
    }));
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    path,
    trail: path === ZIP ? [folder('/A'), folder(ZIP)] : [folder('/A')],
    folders: [],
    archives: path === ZIP ? [] : [folder(ZIP)],
    archive: path === ZIP ? ZIP : null,
    designs:
      path === ZIP
        ? [design(`${ZIP}/1.pes`, ready()), design(`${ZIP}/2.pes`, ready())]
        : [],
  }));
  vi.mocked(api.extract).mockReset().mockResolvedValue(unzipped('Roses'));
});

const button = (name: string) => screen.getByRole('button', { name });
const tile = (name: RegExp) => screen.findByRole('option', { name });
const dialog = () => within(screen.getByRole('dialog'));

test('unzips to a new folder beside the zip file, and undoes it', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/Roses\.zip.*Zip file/));
  await user.click(button('Unzip…'));
  await user.click(dialog().getByRole('button', { name: 'Unzip here' }));
  expect(api.extract).toHaveBeenLastCalledWith(
    {
      zip: ZIP,
      chosen: [],
      folder: '/A',
      newFolder: 'Roses',
      deleteZip: false,
    },
    undefined,
  );
  const status = screen.getByRole('status');
  await vi.waitFor(() =>
    expect(status).toHaveTextContent('Unzipped “Roses.zip” to “A”.'),
  );
  await user.click(button('Undo'));
  expect(api.undoNew).toHaveBeenCalledWith([{ from: ZIP, to: '/A/Roses' }]);
  expect(status).toHaveTextContent('Undone');
});

test('opens a zip file, where nothing can change', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.dblClick(await tile(/Roses\.zip/));
  await user.click(await tile(/1\.pes/));
  for (const name of ['New folder', 'Rename', 'Move to…', 'Copy to…', 'Delete'])
    expect(button(name)).toBeDisabled();
  await user.keyboard('{Delete}{F2}');
  expect(screen.queryByRole('dialog')).toBeNull();
  expect(await tile(/1\.pes/)).toHaveAttribute('draggable', 'false');

  await user.click(button('Unzip…'));
  expect(
    screen.getByRole('dialog', { name: 'Unzip 1 item to…' }),
  ).toBeVisible();
  await user.click(dialog().getByRole('button', { name: 'Unzip here' }));
  expect(vi.mocked(api.extract).mock.lastCall![0]).toMatchObject({
    chosen: [`${ZIP}/1.pes`],
    folder: '/A',
    newFolder: null,
  });
  // Shows where they went.
  expect(await tile(/Roses\.zip/)).toBeVisible();
});

test('asks about names that are taken, and explains failures', async () => {
  vi.mocked(api.extract).mockResolvedValueOnce({
    result: 'clash',
    names: ['1.pes'],
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/Roses\.zip/));
  await user.click(button('Unzip…'));
  await user.click(dialog().getByLabelText(/Put everything in a new folder/));
  await user.click(dialog().getByLabelText(/Move the zip file/));
  await user.click(dialog().getByRole('button', { name: 'Unzip here' }));
  vi.mocked(api.extract).mockRejectedValueOnce('it needs a password');
  await user.click(
    await screen.findByRole('button', {
      name: 'Skip these and unzip the rest',
    }),
  );
  const [request, onClash] = vi.mocked(api.extract).mock.lastCall!;
  expect(request).toMatchObject({ newFolder: null, deleteZip: true });
  expect(onClash).toBe('skip');
  expect(screen.getByRole('status')).toHaveTextContent(
    '“Roses.zip” couldn’t be unzipped: it needs a password.',
  );
});

test('undo puts the zip file first if it was deleted', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/Roses\.zip/));
  await user.click(button('Unzip…'));
  await user.click(dialog().getByLabelText(/Move the zip file/));
  await user.click(dialog().getByRole('button', { name: 'Unzip here' }));
  await vi.waitFor(() => expect(button('Undo')).toBeEnabled());
  await user.click(button('Undo'));
  expect(api.undoNew).not.toHaveBeenCalled();
  expect(screen.getByRole('status')).toHaveTextContent(
    /To get deleted zip files back, restore them/,
  );
  await user.click(button('Undo'));
  expect(api.undoNew).toHaveBeenCalledWith([{ from: ZIP, to: '/A/Roses' }]);
});

test('undo carries on after being cancelled, but gives up on failures', async () => {
  vi.mocked(api.extract).mockResolvedValue(unzipped('1.pes', '2.pes', '3.pes'));
  vi.mocked(api.undoNew).mockResolvedValueOnce({
    deleted: ['/A/1.pes'],
    failed: [{ path: '/A/2.pes', message: 'it can’t be found' }],
    cancelled: true,
  });
  const user = userEvent.setup();
  render(<App />);
  await user.click(await tile(/Roses\.zip/));
  await user.click(button('Unzip…'));
  await user.click(dialog().getByRole('button', { name: 'Unzip here' }));
  await vi.waitFor(() => expect(button('Undo')).toBeEnabled());
  await user.click(button('Undo'));
  await vi.waitFor(() => expect(button('Undo')).toBeEnabled());
  await user.click(button('Undo'));
  expect(api.undoNew).toHaveBeenLastCalledWith([{ from: ZIP, to: '/A/3.pes' }]);
  await vi.waitFor(() => expect(button('Undo')).toBeDisabled());
});
