import { execFileSync } from 'node:child_process';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vitest/config';

/** Such as "970416c", or "970416c-changed" if some changes aren't committed. */
function commit() {
  const args = ['describe', '--always', '--exclude=*', '--abbrev=7'];
  try {
    return execFileSync('git', [...args, '--dirty=-changed'], {
      encoding: 'utf8',
      stdio: ['ignore', 'pipe', 'ignore'],
    }).trim();
  } catch {
    // Downloaded without its history, or Git isn't installed.
    return 'unknown';
  }
}

export default defineConfig({
  plugins: [react()],
  define: { BUILT_FROM: JSON.stringify(commit()) },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/crates/**', '**/target/**'] },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.{ts,tsx}'],
    setupFiles: ['src/testSetup.ts'],
  },
});
