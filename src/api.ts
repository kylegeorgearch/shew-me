import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type * as types from './types';

export type {
  CleanReport,
  ClutterFile,
  ClutterKind,
  ClutterProgress,
  ClutterReport,
  Colour,
  Conversion,
  DeleteReport,
  DesignFile,
  DesignRead,
  DuplicatesReport,
  ExtractRequest,
  Failure,
  Folder,
  FolderCount,
  Move,
  MoveReport as Report,
  MoveResult as TransferResult,
  OpenFolder,
  OtherFile,
  Outcome,
  Places,
  Progress,
  RemoveFirst,
  Sameness,
  SearchFound,
  SetToZip,
  Summary,
  TransferKind,
  ZippedSet,
} from './types';

/** What the user can choose. The app refuses if they haven't been asked. */
export type OnClash = Exclude<types.OnClash, 'refuse'>;

type Limits = Omit<types.Query, 'words'>;

/** What to search for. Anything left out, or undefined, doesn't matter. */
export type SearchQuery = Pick<types.Query, 'words'> & {
  [Name in keyof Limits]: Limits[Name] | undefined;
};

let lastVisit = 0;

/** Goes up every time, even if the page reloads. */
function nextVisit() {
  lastVisit = Math.max(Date.now(), lastVisit + 1);
  return lastVisit;
}

/** Changes when the file does, so an old picture is never shown. */
function pictureAddress(design: types.DesignFile, size: string) {
  const file = convertFileSrc(design.path, 'preview');
  const version = `${design.modified}-${design.size}-${design.colours}`;
  return `${file}?size=${size}&v=${encodeURIComponent(version)}`;
}

/** Everything the interface asks of the app. Failures reject with a message. */
export const api = {
  /** Where the folder tree starts. Slow drives are missing at first. */
  places: () => invoke<types.Places>('places'),
  /** Whether a folder can be reached at the moment. */
  isThere: (path: string) => invoke<boolean>('is_there', { path }),
  /** Finds a missing folder on other drives. Each has its drive's name. */
  findElsewhere: (path: string) =>
    invoke<types.Folder[]>('find_elsewhere', { path }),
  subfolders: (path: string) => invoke<types.Folder[]>('subfolders', { path }),
  /** Resolves to the paths that have no folders inside. */
  withoutSubfolders: (paths: string[]) =>
    invoke<string[]>('without_subfolders', { paths }),
  /** Designs that aren't known yet are read afterwards, each calling `onRead`. */
  openFolder: (
    path: string,
    /** Whether to list files that aren't designs too. */
    withOthers: boolean,
    onRead: (design: types.DesignRead) => void,
  ) =>
    invoke<types.OpenFolder>('open_folder', {
      path,
      withOthers,
      visit: nextVisit(),
      onRead: new Channel(onRead),
    }),
  /** Searches a folder and every folder inside it, until something else is opened. */
  search: (
    path: string,
    query: SearchQuery,
    onFound: (found: types.SearchFound) => void,
  ) =>
    invoke<types.SearchReport>('search', {
      path,
      query,
      visit: nextVisit(),
      onFound: new Channel(onFound),
    }),
  /** Compares every design in a folder and the folders inside it. */
  findDuplicates: (
    path: string,
    sameness: types.Sameness,
    onProgress: (progress: types.DuplicatesProgress) => void,
  ) =>
    invoke<types.DuplicatesReport>('find_duplicates', {
      path,
      sameness,
      visit: nextVisit(),
      onProgress: new Channel(onProgress),
    }),
  /** Finds files that aren't designs. */
  findClutter: (
    path: string,
    onProgress: (progress: types.ClutterProgress) => void,
  ) =>
    invoke<types.ClutterReport>('find_clutter', {
      path,
      visit: nextVisit(),
      onProgress: new Channel(onProgress),
    }),
  /** The first files of one kind that `findClutter` found. */
  clutterFiles: (kind: string) =>
    invoke<types.ClutterFile[]>('clutter_files', { kind }),
  /** Moves everything of some kinds to the bin, apart from the paths in `keep`. */
  cleanUp: (kinds: string[], keep: string[]) =>
    invoke<types.CleanReport>('clean_up', { kinds, keep }),
  /** Which of these files are still where they were. */
  whichExist: (paths: string[]) => invoke<string[]>('which_exist', { paths }),
  /** The search then resolves, with whatever it had found. */
  stopSearch: () => invoke<void>('stop_search', { visit: nextVisit() }),
  /** Reads these designs before the rest of the folder. */
  prioritise: (paths: string[]) => invoke<void>('prioritise', { paths }),
  /** Without `onClash`, nothing happens if any names are already taken. */
  transfer: (
    kind: types.TransferKind,
    paths: string[],
    folder: string,
    onClash?: OnClash,
  ) =>
    invoke<types.MoveResult>('transfer', {
      kind,
      paths,
      folder,
      onClash,
    }),
  /** Opens a file in the program that normally opens it. */
  openFile: (path: string) => invoke<void>('open_file', { path }),
  /**
   * Counts the designs in folders, and every folder inside them. Resolves to
   * null if it was stopped.
   */
  countDesigns: (
    folders: string[],
    onProgress: (count: types.FolderCount) => void,
  ) =>
    invoke<types.FolderCount | null>('count_designs', {
      folders,
      turn: nextVisit(),
      onProgress: new Channel(onProgress),
    }),
  stopCounting: () => invoke<void>('stop_counting', { turn: nextVisit() }),
  /** Moves designs and folders to the bin. */
  delete: (paths: string[]) => invoke<types.DeleteReport>('delete', { paths }),
  /** Moves files made by unzipping or converting to the bin. */
  undoNew: (made: types.Move[]) =>
    invoke<types.DeleteReport>('undo_new', { made }),
  /** How the current job is getting on. */
  progress: () => invoke<types.Progress>('progress'),
  /** Stops it. It then resolves, with whatever had been finished. */
  cancel: () => invoke<void>('cancel'),
  /** Calls back if the window can't close yet. Returns how to stop listening. */
  onCloseBlocked: (callback: () => void) => {
    const stop = listen('close-blocked', callback);
    return () => void stop.then((unlisten) => unlisten());
  },
  /** Stops the current copy or move, then closes the window. */
  stopAndClose: () => invoke<void>('stop_and_close'),
  /** Saves copies as PES files. Without `onClash`, nothing happens if any names are taken. */
  convert: (
    designs: string[],
    folder: string,
    /** Moves them into a folder with this name afterwards. */
    originals: string | null,
    onClash?: OnClash,
  ) =>
    invoke<types.ConvertResult>('convert', {
      designs,
      folder,
      originals,
      onClash,
    }),
  /** Puts the originals back, then moves the new files to the bin. */
  undoConversion: (
    made: types.Move[],
    originals: types.Move[],
    newFolders: string[],
  ) =>
    invoke<types.ConversionUndone>('undo_conversion', {
      made,
      originals,
      newFolders,
    }),
  /**
   * Zips up designs, with one zip file for each set, in a folder inside
   * `root`. The originals then go to the bin.
   */
  zipExtras: (root: string, sets: types.SetToZip[]) =>
    invoke<types.ZipReport>('zip_extras', { root, sets }),
  /** Unpacks them to where they were, then moves the zip files to the bin. */
  undoZipExtras: (zipped: types.ZippedSet[], newFolder: string | null) =>
    invoke<types.ZipsUndone>('undo_zip_extras', { zipped, newFolder }),
  /** Rejects with a message if a folder can't have this name. */
  checkName: (name: string) => invoke<void>('check_name', { name }),
  /** Unpacks a zip file. Without `onClash`, nothing happens if any names are taken. */
  extract: (request: types.ExtractRequest, onClash?: OnClash) =>
    invoke<types.MoveResult>('extract', { request, onClash }),
  /** Removes copies that are still the same as their originals. */
  undoCopy: (copied: types.Move[]) =>
    invoke<types.MoveReport>('undo_copy', { copied }),
  /** Resolves to where the new folder is. */
  createFolder: (parent: string, name: string) =>
    invoke<string>('create_folder', { parent, name }),
  /** Designs keep their extension, so `name` shouldn't include it. */
  rename: (path: string, name: string) =>
    invoke<types.Move>('rename', { path, name }),
  /** Puts files back where they came from, or restores their old names. */
  undoMove: (moved: types.Move[]) =>
    invoke<types.MoveReport>('undo_move', { moved }),
  /** Removes thumbnails until the rest take up no more than `limit` bytes. */
  trimThumbnails: (limit: number, first: types.RemoveFirst) =>
    invoke<void>('trim_thumbnails', { limit, first }),
  /** How many bytes the thumbnails take up. */
  thumbnailSpace: () => invoke<number>('thumbnail_space'),
  /** Notes which designs have just been on screen, so their thumbnails stay. */
  viewed: (paths: string[]) => invoke<void>('viewed', { paths }),
  /** The address of a small picture, for the grid. */
  thumbnail: (design: types.DesignFile) => pictureAddress(design, 'small'),
  /** The address of a picture with its longest side this many pixels long. */
  picture: (design: types.DesignFile, side: number) =>
    pictureAddress(design, String(side)),
};
