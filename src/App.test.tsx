import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type Folder, type OpenFolder } from './api';
import { App } from './App';
import { design, places, ready } from './testData';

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
    archives: [],
    archive: null,
    designs: [],
  };
}

beforeEach(() => {
  localStorage.clear();
  vi.mocked(api.places).mockResolvedValue(
    places(folder('/Home'), folder('/Home/Designs')),
  );
  vi.mocked(api.subfolders).mockImplementation(async (path) =>
    disk[path]!.map(folder),
  );
  vi.mocked(api.withoutSubfolders).mockImplementation(async (paths) =>
    paths.filter((path) => disk[path]?.length === 0),
  );
  vi.mocked(api.isThere).mockImplementation(async (path) => path in disk);
  vi.mocked(api.findElsewhere).mockResolvedValue([]);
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
  expect(await screen.findByRole('listbox')).toBeVisible();
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
});

test('clicking a design opens its details until they are closed', async () => {
  localStorage.setItem('lastFolder', '/Home');
  const hare = design('/Home/hare.pes', null);
  vi.mocked(api.openFolder).mockImplementation(
    async (path, _others, onRead) => {
      setTimeout(() => onRead({ path: hare.path, outcome: ready() }));
      return { ...open(path), designs: [hare] };
    },
  );
  const user = userEvent.setup();
  render(<App />);
  const tile = await screen.findByRole('option', { name: /hare/ });
  expect(screen.queryByRole('complementary')).not.toBeInTheDocument();

  await user.click(tile);
  const details = within(screen.getByRole('complementary'));
  expect(await details.findByText('64.1 mm')).toBeVisible();

  await user.click(details.getByRole('button', { name: 'Close details' }));
  expect(screen.queryByRole('complementary')).not.toBeInTheDocument();
  await user.click(tile);
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('complementary')).not.toBeInTheDocument();
});

test('only folders with folders inside have an arrow', async () => {
  localStorage.setItem('lastFolder', '/Home/Designs');
  const user = userEvent.setup();
  render(<App />);
  await user.click(
    await tree().findByRole('button', { name: 'Expand Designs' }),
  );
  await tree().findByRole('button', { name: 'Animals' });
  const arrow = (name: string) =>
    tree().queryByRole('button', { name: `Expand ${name}` });
  await vi.waitFor(() => expect(arrow('Animals')).not.toBeInTheDocument());
  expect(arrow('Flowers')).not.toBeInTheDocument();

  disk['/Home/Designs/Animals'] = ['/Home/Designs/Animals/Cats'];
  await user.click(screen.getByRole('button', { name: 'Refresh' }));
  await vi.waitFor(() => expect(arrow('Animals')).toBeVisible());
  expect(arrow('Flowers')).not.toBeInTheDocument();

  disk['/Home/Designs/Animals'] = [];
  await user.click(screen.getByRole('button', { name: 'Refresh' }));
  await vi.waitFor(() => expect(arrow('Animals')).not.toBeInTheDocument());
});

test('folders keep their arrows if checking fails', async () => {
  vi.mocked(api.withoutSubfolders).mockRejectedValue('It has gone.');
  render(<App />);
  expect(
    await screen.findByRole('button', { name: 'Expand Home' }),
  ).toBeVisible();
});

/** Pretends that whatever is being watched has been scrolled near. */
let scrollNear: () => void;

const row = (name: string) => tree().queryByRole('button', { name });

test('only fills in a long list of folders when it is scrolled near', async () => {
  vi.stubGlobal(
    'IntersectionObserver',
    class {
      constructor(callback: (entries: object[]) => void) {
        scrollNear = () => callback([{ isIntersecting: true }]);
      }
      observe() {}
      disconnect() {}
    },
  );
  const paths = Array.from({ length: 250 }, (_, i) => `/Home/Many/${i}`);
  disk['/Home']!.push('/Home/Many');
  disk['/Home/Many'] = paths;
  paths.forEach((path) => (disk[path] = []));
  localStorage.setItem('lastFolder', '/Home/Many/249');
  render(<App />);
  // The open folder is always shown, however far down it is.
  await vi.waitFor(() => expect(row('249')).toBeVisible());
  expect(row('0')).toBeVisible();
  expect(row('150')).toBeNull();
  const checked = vi.mocked(api.withoutSubfolders).mock.calls.flat(2);
  expect(checked).not.toContain('/Home/Many/150');

  // It stays after opening another folder.
  await userEvent.click(row('0')!);
  await vi.waitFor(() => expect(trail()).toEqual(['Home', 'Many', '0']));
  expect(row('249')).toBeVisible();

  act(() => scrollNear());
  expect(row('150')).toBeVisible();
  vi.unstubAllGlobals();
});

test('opens designs in another program', async () => {
  disk['/Home/Designs/Flowers'] = [];
  localStorage.setItem('lastFolder', '/Home/Designs/Flowers');
  vi.mocked(api.openFolder).mockImplementation(async (path) => ({
    ...open(path),
    archives: [],
    archive: null,
    designs: [design('/f/1.pes', ready()), design('/f/2.pes', ready())],
  }));
  vi.mocked(api.openFile).mockReset().mockResolvedValue(undefined);
  const user = userEvent.setup();
  render(<App />);
  const [first, second] = await screen.findAllByRole('option', {
    name: /pes/,
  });

  // The second click can land on something else, once the details are open.
  fireEvent.click(first!, { detail: 1 });
  const details = await screen.findByRole('complementary');
  fireEvent.click(second!, { detail: 2 });
  expect(api.openFile).toHaveBeenLastCalledWith('/f/1.pes');
  expect(first).toHaveAttribute('aria-selected', 'true');
  expect(second).toHaveAttribute('aria-selected', 'false');

  fireEvent.click(second!, { detail: 1 });
  screen.getByRole('listbox').focus();
  await user.keyboard('{Enter}');
  expect(api.openFile).toHaveBeenLastCalledWith('/f/2.pes');

  vi.mocked(api.openFile).mockRejectedValue('no program opens it');
  await user.click(
    within(details).getByRole('button', { name: 'Open in its usual program' }),
  );
  expect(api.openFile).toHaveBeenCalledTimes(3);
  expect(screen.getByRole('status')).toHaveTextContent(
    '“2.pes” couldn’t be opened: no program opens it.',
  );
});
