/** What the user can change. To add a setting, give it a usual value here. */
export interface Settings {
  /** Whether originals move into a folder after converting. */
  moveOriginals: boolean;
  /** What that folder is called. */
  originalsFolder: string;
  /** Whether to list files that aren't designs. */
  showOthers: boolean;
}

export const USUAL_SETTINGS: Settings = {
  moveOriginals: false,
  originalsFolder: 'originals',
  showOthers: false,
};

const KEY = 'settings';

/** Anything missing, or that makes no sense, goes back to usual. */
export function readSettings(): Settings {
  const settings = { ...USUAL_SETTINGS };
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    for (const [name, usual] of Object.entries(USUAL_SETTINGS)) {
      const value = saved?.[name];
      if (typeof value === typeof usual) {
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
