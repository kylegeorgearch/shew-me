import type { RemoveFirst } from './api';

/** How much space thumbnails can use, in megabytes. */
export const THUMBNAIL_LIMITS = [250, 500, 1024, 2048, 5120];

/** What sizes are shown in. */
export type Units = 'mm' | 'cm' | 'in';

const UNITS: Units[] = ['mm', 'cm', 'in'];

/** The longest a design's side can be, in millimetres. 0 is no limit. */
export const MAX_SIZES = [400, 600, 800, 1000, 1500, 2000, 0];

export const REMOVE_FIRST: RemoveFirst[] = ['leastRecentlyViewed', 'oldest'];

/** What the user can change. To add a setting, give it a usual value here. */
export interface Settings {
  /** Whether originals move into a folder after converting. */
  moveOriginals: boolean;
  /** What that folder is called. */
  originalsFolder: string;
  /** Whether to list files that aren't designs. */
  showOthers: boolean;
  units: Units;
  /** Designs with a longer side than this are broken, in millimetres. */
  maxSize: number;
  /** The most space that thumbnails can use, in megabytes. */
  thumbnailLimit: number;
  /** Which thumbnails go when that's full. */
  removeFirst: RemoveFirst;
}

export const USUAL_SETTINGS: Settings = {
  moveOriginals: false,
  originalsFolder: 'originals',
  showOthers: false,
  units: 'mm',
  maxSize: 1000,
  thumbnailLimit: 1024,
  removeFirst: 'leastRecentlyViewed',
};

/** Settings that can only be one of a few things. */
const CHOICES: { [Name in keyof Settings]?: Settings[Name][] } = {
  units: UNITS,
  maxSize: MAX_SIZES,
  thumbnailLimit: THUMBNAIL_LIMITS,
  removeFirst: REMOVE_FIRST,
};

const KEY = 'settings';

/** Anything missing, or that makes no sense, goes back to usual. */
export function readSettings(): Settings {
  const settings = { ...USUAL_SETTINGS };
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    for (const [name, usual] of Object.entries(USUAL_SETTINGS)) {
      const value = saved?.[name];
      const choices: unknown[] | undefined = CHOICES[name as keyof Settings];
      const isAllowed = choices
        ? choices.includes(value)
        : typeof value === typeof usual;
      if (isAllowed) {
        Object.assign(settings, { [name]: value });
      }
    }
  } catch {
    // It's damaged, so there's nothing to keep.
  }
  return settings;
}

export function saveSettings(settings: Settings) {
  localStorage.setItem(KEY, JSON.stringify(settings));
}
