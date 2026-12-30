import { readFileSync } from 'node:fs';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { version } from '../package.json';
import { api } from './api';
import { App } from './App';
import { COMMIT, RELEASES } from './releases';
import { places } from './testData';

vi.mock('./api');

test('shows the version and what is in it', async () => {
  vi.mocked(api.places).mockResolvedValue(places());
  const user = userEvent.setup();
  render(<App />);
  await user.click(screen.getByRole('button', { name: 'About Shew Me' }));
  const about = screen.getByRole('dialog', { name: 'About Shew Me' });
  expect(about).toHaveTextContent(`You have version ${version} (${COMMIT}).`);
  expect(COMMIT).toMatch(/^([0-9a-f]{7,}(-changed)?|unknown)$/);
  const changes = within(about).getAllByRole('listitem');
  expect(changes[0]).toHaveTextContent(RELEASES[0].changes[0]!);
  await user.click(within(about).getByRole('button', { name: 'Close' }));
  expect(screen.queryByRole('dialog')).toBeNull();
});

// If this fails, see "New versions" in AGENTS.md.
test('the newest version listed is the one being built', () => {
  expect(RELEASES[0].version).toBe(version);
  // Where the installer gets it from.
  const cargo = readFileSync('Cargo.toml', 'utf8');
  expect(/^version = "(.*)"$/m.exec(cargo)?.[1]).toBe(version);
});
