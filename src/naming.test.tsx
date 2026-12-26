import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

vi.mock('./api');

let folders: Folder[];
let designs: string[];

beforeEach(() => {
  folders = [{ name: 'Roses', path: '/A/Roses' }];
  designs = ['/A/hare v1.5.pes'];
  localStorage.setItem('lastFolder', '/A');
  vi.mocked(api.places).mockResolvedValue(places());
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    path,
    trail: [{ name: 'A', path }],
    folders,
    archives: [],
    archive: null,
    designs: designs.map((file) => design(file, ready())),
  }));
  vi.mocked(api.createFolder)
    .mockReset()
    .mockImplementation(async (parent, name) => {
      const path = `${parent}/${name}`;
      folders = [...folders, { name, path }];
      return path;
    });
  vi.mocked(api.rename).mockReset();
});

const button = (name: string) => screen.getByRole('button', { name });

test('creates a folder and selects it', async () => {
  const user = userEvent.setup();
  render(<App />);
  await screen.findByRole('option', { name: /Roses/ });
  await user.click(button('New folder'));
  await user.type(screen.getByLabelText('Name'), 'Tulips{Enter}');
  expect(api.createFolder).toHaveBeenCalledExactlyOnceWith('/A', 'Tulips');
  expect(
    await screen.findByRole('option', { name: /Tulips/, selected: true }),
  ).toBeVisible();
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});

test('renames a design without showing its extension, and undoes it', async () => {
  vi.mocked(api.rename).mockImplementation(async (from) => {
    designs = ['/A/Hare.pes'];
    return { from, to: '/A/Hare.pes' };
  });
  vi.mocked(api.undoMove).mockImplementation(async ([move]) => ({
    moved: [{ from: move!.to, to: move!.from }],
    failed: [],
    cancelled: false,
  }));
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole('option', { name: /hare/ }));
  await user.keyboard('{F2}');
  const input = screen.getByLabelText('Name');
  expect(input).toHaveValue('hare v1.5');
  await user.clear(input);
  await user.type(input, 'Hare{Enter}');
  expect(api.rename).toHaveBeenCalledWith('/A/hare v1.5.pes', 'Hare');
  const status = screen.getByRole('status');
  await vi.waitFor(() => expect(status).toHaveTextContent('to “Hare.pes”'));

  await user.click(button('Undo'));
  await vi.waitFor(() =>
    expect(status).toHaveTextContent('the name is “hare v1.5.pes” again'),
  );
});

test('keeps the dialog open when a name cannot be used', async () => {
  vi.mocked(api.rename).mockRejectedValue('Names can’t include ?');
  const user = userEvent.setup();
  render(<App />);
  expect(button('Rename')).toBeDisabled();
  await user.click(await screen.findByRole('option', { name: /Roses/ }));
  await user.click(button('Rename'));
  await user.type(screen.getByLabelText('Name'), 'What?{Enter}');
  expect(await screen.findByText('Names can’t include ?')).toBeVisible();
  expect(screen.getByRole('dialog')).toBeVisible();
  await user.click(button('Cancel'));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
});
