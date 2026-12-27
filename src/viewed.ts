import { api } from './api';

/** Long enough that scrolling is over, and several screens are saved at once. */
const SAVE_AFTER_MS = 5000;

let day = '';
/** Designs already noted today, so there's nothing more to save. */
let noted = new Set<string>();
let waiting: string[] = [];

/** Notes that these designs' thumbnails have been on screen. */
export function noteViewed(paths: string[]) {
  const today = new Date().toDateString();
  if (day !== today) {
    day = today;
    noted = new Set();
  }
  const fresh = paths.filter((path) => !noted.has(path));
  if (fresh.length === 0) return;
  for (const path of fresh) noted.add(path);
  if (waiting.length === 0) {
    setTimeout(() => {
      const batch = waiting;
      waiting = [];
      void api.viewed(batch);
    }, SAVE_AFTER_MS);
  }
  waiting.push(...fresh);
}
