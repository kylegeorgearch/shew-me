import { fireEvent, render, screen, within } from '@testing-library/react';
import { beforeEach, expect, test, vi } from 'vitest';
import { api } from './api';
import { DetailsPane } from './DetailsPane';
import { design, ready } from './testData';

vi.mock('./api');

beforeEach(() => localStorage.clear());

const show = (outcome: Parameters<typeof design>[1]) =>
  render(
    <DetailsPane
      design={design('/a/hare.pes', outcome)}
      outcome={outcome}
      onOpen={() => {}}
      onClose={() => {}}
    />,
  );

const fact = (name: string) =>
  screen.getByText(name).parentElement!.querySelector('dd')!.textContent;

test('shows the details and every thread', () => {
  show(ready({ name: 'Hare', stitches: 17871, threadChanges: 5 }));
  expect(screen.getByRole('heading', { name: 'hare.pes' })).toBeVisible();
  expect(screen.getByRole('img', { name: /hare/ })).toBeInTheDocument();
  expect(fact('Design name')).toBe('Hare');
  expect(fact('Width')).toBe('64.1 mm');
  expect(fact('Height')).toBe('120.0 mm');
  expect(fact('Stitches')).toBe('17,871');
  expect(fact('Thread changes')).toBe('5');
  expect(fact('File size')).toBe('1 KB');

  expect(screen.getByRole('heading', { name: '2 colours' })).toBeVisible();
  const threads = within(screen.getByRole('list')).getAllByRole('listitem');
  expect(threads[0]).toHaveTextContent('Red');
  expect(threads[0]).toHaveTextContent('Brother 5');
  expect(screen.queryByRole('note')).not.toBeInTheDocument();
});

test('warns when part of the design is missing', () => {
  show(ready({ truncated: true }));
  expect(screen.getByRole('note')).toHaveTextContent('may not sew properly');
});

test('warns when a design is too big to be right', () => {
  show(ready({ width: 10_001 }));
  expect(screen.getByRole('note')).toHaveTextContent('probably broken');
  expect(fact('Width')).toBe('1000.1 mm');
});

test.each([
  { hasColours: true, coloursFrom: null, note: /^$/ },
  { hasColours: false, coloursFrom: null, note: /only examples/ },
  { hasColours: true, coloursFrom: 'hare.rgb', note: /from “hare.rgb”\.$/ },
  { hasColours: false, coloursFrom: 'hare.rgb', note: /The rest are only/ },
])('says where the colours came from: %o', ({ note, ...changes }) => {
  show(ready(changes));
  const shown = screen.queryByText(/only examples|These colours/);
  expect(shown?.textContent ?? '').toMatch(note);
});

test('explains why a design cannot be shown', () => {
  show({ status: 'failed', message: 'this design file is damaged' });
  expect(screen.getByText(/can’t be shown: this design file/)).toBeVisible();
  expect(screen.queryByRole('img')).not.toBeInTheDocument();
  expect(fact('File size')).toBe('1 KB');
});

const picture = () => screen.getByRole('img');
const edge = () => screen.getByRole('separator', { name: 'Width of details' });
const drag = (from: number, to: number) => {
  fireEvent.pointerDown(edge(), { clientX: from, button: 0 });
  fireEvent.pointerMove(edge(), { clientX: to });
};

test('can be made wider, and remembers it', () => {
  window.innerWidth = 1280;
  const { unmount } = show(ready());
  expect(edge()).toHaveAttribute('aria-valuenow', '340');
  drag(900, 800);
  expect(edge()).toHaveAttribute('aria-valuenow', '440');
  expect(screen.getByRole('complementary')).toHaveStyle({ width: '440px' });
  // It isn't saved until the user lets go.
  expect(localStorage.getItem('detailsWidth')).toBeNull();
  fireEvent.pointerUp(edge());
  fireEvent.pointerMove(edge(), { clientX: 100 });
  expect(edge()).toHaveAttribute('aria-valuenow', '440');

  unmount();
  show(ready());
  expect(edge()).toHaveAttribute('aria-valuenow', '440');
  fireEvent.doubleClick(edge());
  expect(edge()).toHaveAttribute('aria-valuenow', '340');
});

test('always leaves room for the designs', () => {
  window.innerWidth = 1280;
  show(ready());
  drag(900, 0);
  fireEvent.pointerUp(edge());
  expect(edge()).toHaveAttribute('aria-valuenow', '780');

  window.innerWidth = 800;
  fireEvent(window, new Event('resize'));
  expect(edge()).toHaveAttribute('aria-valuenow', '300');
  // A click isn't a new choice, so the width comes back with the window.
  fireEvent.pointerDown(edge(), { clientX: 500, button: 0 });
  fireEvent.pointerUp(edge());
  window.innerWidth = 1280;
  fireEvent(window, new Event('resize'));
  expect(edge()).toHaveAttribute('aria-valuenow', '780');
});

test('can be resized with the keyboard', () => {
  window.innerWidth = 1280;
  show(ready());
  for (const [key, width] of [
    ['ArrowLeft', '360'],
    ['ArrowRight', '340'],
    ['Home', '280'],
    ['ArrowRight', '280'],
    ['End', '780'],
  ]) {
    fireEvent.keyDown(edge(), { key });
    expect(edge()).toHaveAttribute('aria-valuenow', width);
  }
});

test('draws a bigger picture when there is room for it', () => {
  window.innerWidth = 2500;
  vi.mocked(api.thumbnail).mockReturnValue('small');
  vi.mocked(api.picture).mockImplementation((_, side) => `big-${side}`);
  show(ready());
  expect(picture()).toHaveAttribute('src', 'big-900');
  expect(picture().style.backgroundImage).toContain('small');
  fireEvent.load(picture());
  expect(picture().style.backgroundImage).toBe('none');

  drag(2000, 1000);
  expect(picture()).toHaveAttribute('src', 'big-900');
  fireEvent.pointerUp(edge());
  expect(picture()).toHaveAttribute('src', 'big-1400');
  // The last one stays until the new one is ready.
  expect(picture().style.backgroundImage).toContain('big-900');
});
