import { createContext } from 'react';
import { USUAL_SETTINGS } from './settings';

/** For anything deep inside the app that depends on a setting. */
export const SettingsContext = createContext(USUAL_SETTINGS);
