import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type OpenFolder } from './api';
import { App } from './App';

vi.mock('./api');

const folder = (path: string): Folder => ({
  name: path.split('/').at(-1)!,
  path,
});

/** A small pretend disk: each folder and the folders inside it. */
const disk: Record<string, string[]> = {
  '/Home': ['/Home/Designs'],
  '/Home/Designs': ['/Home/Designs/Animals', '/Home/Designs/Flowers'],
  '/Home/Designs/Animals': [],
  '/Home/Designs/Flowers': [],
};

function open(path: string): OpenFolder {
  const parts = path.split('/').slice(1);
  const trail = parts.map((_, i) => `/${parts.slice(0, i + 1).join('/')}`);
  return {
    path,
    trail: trail.map(folder),
    folders: disk[path]!.map(folder),
    designs: [],
  };
}

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.places).mockResolvedValue([
    folder('/Home'),
    folder('/Home/Designs'),
  ]);
  vi.mocked(api.subfolders).mockImplementation(async (path) =>
    disk[path]!.map(folder),
  );
  vi.mocked(api.openFolder).mockImplementation(async (path) => {
    // The app rejects with plain messages, not Error objects.
    // oxlint-disable-next-line prefer-promise-reject-errors
    return path in disk ? open(path) : Promise.reject('It has gone.');
  });
});

const tree = () => within(screen.getByRole('navigation', { name: 'Folders' }));
const trail = () =>
  within(screen.getByRole('navigation', { name: 'Current folder' }))
    .queryAllByRole('button')
    .map((button) => button.textContent);

test('opens folders from the tree and goes back, forward and up', async () => {
  const user = userEvent.setup();
  render(<App />);
  await user.click(await screen.findByRole('button', { name: 'Expand Home' }));
  await user.click(await screen.findByRole('button', { name: 'Home' }));
  await vi.waitFor(() => expect(trail()).toEqual(['Home']));

  await user.click(tree().getAllByRole('button', { name: 'Designs' })[0]!);
  await vi.waitFor(() => expect(trail()).toEqual(['Home', 'Designs']));

  await user.click(screen.getByRole('button', { name: 'Back' }));
  await vi.waitFor(() => expect(trail()).toEqual(['Home']));
  await user.click(screen.getByRole('button', { name: 'Forward' }));
  await vi.waitFor(() => expect(trail()).toEqual(['Home', 'Designs']));
  await user.click(screen.getByRole('button', { name: 'Up' }));
  await vi.waitFor(() => expect(trail()).toEqual(['Home']));
});

test('reopens the last folder and shows it once in the tree', async () => {
  localStorage.setItem('lastFolder', '/Home/Designs/Animals');
  render(<App />);
  const animals = await tree().findByRole('button', { name: 'Animals' });
  expect(animals).toHaveAttribute('aria-current', 'page');
  expect(screen.getByRole('button', { name: 'Expand Home' })).toBeVisible();
});

test('explains when a folder cannot be opened, and can recover', async () => {
  localStorage.setItem('lastFolder', '/Gone');
  const user = userEvent.setup();
  render(<App />);
  expect(await screen.findByRole('alert')).toHaveTextContent('It has gone.');
  await user.click(await screen.findByRole('button', { name: 'Home' }));
  expect(await screen.findByText(/no designs/)).toBeVisible();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});
