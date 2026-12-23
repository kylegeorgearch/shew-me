import { invoke } from '@tauri-apps/api/core';

export interface Folder {
  name: string;
  path: string;
}

export interface DesignFile {
  name: string;
  path: string;
  size: number;
  /** Milliseconds since 1970. */
  modified: number;
}

export interface OpenFolder {
  path: string;
  /** This folder and everything above it, from the top down. */
  trail: Folder[];
  folders: Folder[];
  designs: DesignFile[];
}

/** Everything the interface asks of the app. Failures reject with a message. */
export const api = {
  places: () => invoke<Folder[]>('places'),
  subfolders: (path: string) => invoke<Folder[]>('subfolders', { path }),
  openFolder: (path: string) => invoke<OpenFolder>('open_folder', { path }),
};
