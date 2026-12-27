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
    undefined,
  );
  await user.click(await screen.findByRole('button', { name: /Keep both/ }));
  expect(vi.mocked(api.convert).mock.lastCall![2]).toBe('keepBoth');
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
