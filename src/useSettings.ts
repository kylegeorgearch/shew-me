import { useState } from 'react';
import {
  readSettings,
  saveSettings,
  USUAL_SETTINGS,
  type Settings,
} from './settings';

/** The user's settings, which are kept for next time as soon as they change. */
export function useSettings() {
  const [settings, setSettings] = useState(readSettings);
  const change = (changes: Partial<Settings>) => {
    const changed = { ...settings, ...changes };
    setSettings(changed);
    saveSettings(changed);
  };
  return { settings, change, reset: () => change(USUAL_SETTINGS) };
}

export type SettingsStore = ReturnType<typeof useSettings>;
