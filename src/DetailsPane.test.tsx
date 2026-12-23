import { render, screen, within } from '@testing-library/react';
import { expect, test, vi } from 'vitest';
import { DetailsPane } from './DetailsPane';
import { design, ready } from './testData';

vi.mock('./api');

const show = (outcome: Parameters<typeof design>[1]) =>
  render(
    <DetailsPane
      design={design('/a/hare.pes', outcome)}
      outcome={outcome}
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

test('says when the colours are only examples', () => {
  const { unmount } = show(ready({ hasColours: false }));
  expect(screen.getByText(/only examples/)).toBeVisible();
  unmount();
  show(ready());
  expect(screen.queryByText(/only examples/)).not.toBeInTheDocument();
});

test('explains why a design cannot be shown', () => {
  show({ status: 'failed', message: 'this design file is damaged' });
  expect(screen.getByText(/can’t be shown: this design file/)).toBeVisible();
  expect(screen.queryByRole('img')).not.toBeInTheDocument();
  expect(fact('File size')).toBe('1 KB');
});
