import {
  createEvent,
  fireEvent,
  render,
  screen,
  within,
} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { beforeEach, expect, test, vi } from 'vitest';
import { api, type DesignFile, type Outcome } from './api';
import { Contents } from './Contents';
import type { DropItems } from './dragging';
import { NOTHING_SELECTED } from './selection';
import { design, ready } from './testData';

vi.mock('./api');

const onOpenFolder = vi.fn<(path: string) => void>();
const onDropItems = vi.fn<DropItems>();

beforeEach(() => {
  onOpenFolder.mockClear();
  onDropItems.mockClear();
  vi.mocked(api.prioritise).mockReset().mockResolvedValue();
});

function Example(props: {
  designs: DesignFile[];
  outcomes?: Map<string, Outcome>;
}) {
  const [selection, setSelection] = useState(NOTHING_SELECTED);
  return (
    <Contents
      shown={{
        id: '/a',
        path: '/a',
        folders: [{ name: 'More', path: '/a/More' }],
        archives: [],
        others: [],
        designs: props.designs,
      }}
      outcomes={props.outcomes ?? new Map()}
      emptyText="Nothing here."
      selection={selection}
      cutPaths={new Set()}
      onSelectionChange={setSelection}
      onOpenFolder={onOpenFolder}
      onOpenFile={() => {}}
      onDropItems={onDropItems}
    />
  );
}

// The sort menu has options too, so look only in the grid.
const grid = () => within(screen.getByRole('listbox'));

const names = () =>
  grid()
    .getAllByRole('option')
    .map((option) => option.querySelector('.tile-name')?.textContent);

test('shows stitches, size and colours under each design', () => {
  const stitches = 17871;
  render(<Example designs={[design('/a/hare.pes', ready({ stitches }))]} />);
  const tile = grid().getByRole('option', { name: /hare/ });
  expect(tile).toHaveTextContent('17,871 stitches');
  expect(tile).toHaveTextContent('64 × 120 mm');
  expect(tile).toHaveTextContent('2 colours');
});

test('shows designs being read, then their details or failure', () => {
  const designs = [design('/a/1.pes', null), design('/a/2.pes', null)];
  const { rerender } = render(<Example designs={designs} />);
  expect(screen.getAllByText('Reading…')).toHaveLength(2);
  expect(screen.getByText(/2 still to read/)).toBeVisible();

  const outcomes = new Map<string, Outcome>([
    ['/a/1.pes', ready({ stitches: 1 })],
    ['/a/2.pes', { status: 'failed', message: 'damaged' }],
  ]);
  rerender(<Example designs={designs} outcomes={outcomes} />);
  expect(screen.getByText('1 stitch')).toBeVisible();
  expect(screen.getByText('Can’t be read')).toBeVisible();
  expect(screen.queryByText(/still to read/)).not.toBeInTheDocument();
});

test('sorts by details, with folders first and unread designs last', async () => {
  const user = userEvent.setup();
  render(
    <Example
      designs={[
        design('/a/many.pes', ready({ stitches: 900 })),
        design('/a/unread.pes', null),
        design('/a/few.pes', ready({ stitches: 5 })),
      ]}
    />,
  );
  await user.selectOptions(screen.getByLabelText('Sort by'), 'Stitches');
  expect(names()).toEqual(['More', 'few.pes', 'many.pes', 'unread.pes']);
  await user.click(screen.getByRole('button', { name: 'Fewest first' }));
  expect(names()).toEqual(['More', 'many.pes', 'few.pes', 'unread.pes']);
});

test('draws and prioritises only what is on screen', async () => {
  const designs = Array.from({ length: 5000 }, (_, i) =>
    design(`/a/${i}.pes`, null),
  );
  render(<Example designs={designs} />);
  const drawn = grid().getAllByRole('option').length;
  expect(drawn).toBeLessThan(40);
  await vi.waitFor(() => expect(api.prioritise).toHaveBeenCalledOnce());
  expect(vi.mocked(api.prioritise).mock.calls[0]![0]).toHaveLength(drawn - 1);
});

test('works with the keyboard', async () => {
  const user = userEvent.setup();
  render(<Example designs={[design('/a/1.pes', ready())]} />);
  await user.click(screen.getByRole('listbox'));
  await user.keyboard('{ArrowRight}{ArrowRight}');
  expect(grid().getByRole('option', { selected: true })).toHaveTextContent(
    '1.pes',
  );
  await user.keyboard('{Home}{Enter}');
  expect(onOpenFolder).toHaveBeenCalledExactlyOnceWith('/a/More');
});

const dataTransfer = { setData() {}, setDragImage() {} };
const drag = (type: 'dragStart' | 'dragOver' | 'drop', element: Element) => {
  const event = createEvent[type](element, { dataTransfer });
  fireEvent(element, event);
  return event;
};

const tile = (name: string) =>
  grid().getByRole('option', { name: new RegExp(name) });

test('drags every selected design, or just the one if not selected', async () => {
  const user = userEvent.setup();
  render(
    <Example
      designs={['1', '2', '3'].map((name) => design(`/a/${name}.pes`, ready()))}
    />,
  );
  await user.click(tile('1.pes'));
  await user.keyboard('{Control>}');
  await user.click(tile('3.pes'));
  await user.keyboard('{/Control}');
  expect(screen.getByText(/2 selected/)).toBeVisible();

  drag('dragStart', tile('3.pes'));
  // Only a folder accepts them.
  expect(drag('dragOver', tile('2.pes')).defaultPrevented).toBe(false);
  expect(drag('dragOver', tile('More')).defaultPrevented).toBe(true);
  drag('drop', tile('More'));
  const more = { name: 'More', path: '/a/More' };
  expect(onDropItems).toHaveBeenLastCalledWith(
    { paths: ['/a/1.pes', '/a/3.pes'], noun: 'design' },
    more,
  );

  drag('dragStart', tile('2.pes'));
  drag('drop', tile('More'));
  expect(onDropItems).toHaveBeenLastCalledWith(
    { paths: ['/a/2.pes'], noun: 'design' },
    more,
  );

  // A folder can be dragged too, but not into itself.
  drag('dragStart', tile('More'));
  expect(drag('dragOver', tile('More')).defaultPrevented).toBe(false);
});

test('scrolls to what was selected with the keyboard', async () => {
  const user = userEvent.setup();
  const designs = Array.from({ length: 500 }, (_, i) =>
    design(`/a/${i}.pes`, ready()),
  );
  render(<Example designs={designs} />);
  screen.getByRole('listbox').focus();
  await user.keyboard('{End}');
  expect(screen.getByRole('listbox').scrollTop).toBeGreaterThan(10_000);
  await user.keyboard('{Home}');
  expect(screen.getByRole('listbox').scrollTop).toBe(0);
});

const firstDesign = () => grid().getAllByRole('option')[1]!;
const button = (name: string) => screen.getByRole('button', { name });

test('zooms in and out as far as it can, and remembers it', async () => {
  localStorage.clear();
  const user = userEvent.setup();
  vi.mocked(api.thumbnail).mockReturnValue('small');
  vi.mocked(api.picture).mockImplementation((_, side) => `big-${side}`);
  const designs = Array.from({ length: 500 }, (_, i) =>
    design(`/a/${i}.pes`, ready()),
  );
  const { unmount } = render(<Example designs={designs} />);
  const usual = parseInt(firstDesign().style.height, 10);
  const picture = () => firstDesign().querySelector('img');
  expect(picture()).toHaveAttribute('src', 'small');

  await user.click(button('Bigger pictures'));
  const bigger = parseInt(firstDesign().style.height, 10);
  expect(bigger).toBeGreaterThan(usual);
  // The thumbnail would be blurry, but will do for now.
  expect(picture()).toHaveAttribute('src', 'big-512');
  expect(picture()!.style.backgroundImage).toContain('small');
  unmount();
  render(<Example designs={designs} />);
  expect(parseInt(firstDesign().style.height, 10)).toBe(bigger);

  await user.keyboard('{Control>}0{/Control}');
  expect(parseInt(firstDesign().style.height, 10)).toBe(usual);
  await user.keyboard('{Control>}----------{/Control}');
  expect(parseInt(firstDesign().style.height, 10)).toBeLessThan(usual);
  expect(button('Smaller pictures')).toBeDisabled();
  await user.keyboard('{Control>}=++++++++++{/Control}');
  expect(button('Bigger pictures')).toBeDisabled();
  expect(button('Smaller pictures')).toBeEnabled();
});
