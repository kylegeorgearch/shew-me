import { Channel, convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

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
  /** Changes when the design's colour lists do. */
  colours: string;
  /** Null until the design has been read. */
  outcome: Outcome | null;
}

export type Outcome =
  | { status: 'ready'; summary: Summary }
  | { status: 'failed'; message: string };

export interface Summary {
  format: string;
  name: string | null;
  /** Tenths of a millimetre. */
  width: number;
  /** Tenths of a millimetre. */
  height: number;
  stitches: number;
  jumps: number;
  trims: number;
  threadChanges: number;
  colours: Colour[];
  /** False when the colours are only stand-ins, because the file has none. */
  hasColours: boolean;
  /** The name of the colour list used, if the colours came from one. */
  coloursFrom: string | null;
  /** Part of the design is missing from the file. */
  truncated: boolean;
}

export interface Colour {
  /** Such as "#ff0000". */
  hex: string;
  name: string | null;
  brand: string | null;
  code: string | null;
}

export interface Move {
  from: string;
  to: string;
  /** Files that went along with a design, such as a list of its colours. */
  with?: Move[];
}

export interface Failure {
  path: string;
  message: string;
}

export interface Progress {
  /** Files finished so far. */
  done: number;
  /** Zero until it's known. */
  total: number;
}

export interface Report {
  /** What was moved, copied, renamed or put back. */
  moved: Move[];
  failed: Failure[];
  /** The user stopped it. Anything in neither list hasn't been touched. */
  cancelled: boolean;
}

export interface DeleteReport {
  deleted: string[];
  /** Can include a colour list whose design did go. */
  failed: Failure[];
  /** The user stopped it. Anything in neither list hasn't been touched. */
  cancelled: boolean;
}

export type TransferKind = 'copy' | 'move';

export type OnClash = 'skip' | 'keepBoth';

export type TransferResult =
  /** Nothing has happened, because these names are already taken. */
  { result: 'clash'; names: string[] } | ({ result: 'done' } & Report);

export interface DesignRead {
  path: string;
  outcome: Outcome;
}

export interface OpenFolder {
  path: string;
  /** This folder and everything above it, from the top down. */
  trail: Folder[];
  folders: Folder[];
  /** Zip files, which can be opened too. */
  archives: Folder[];
  designs: DesignFile[];
  /** The zip file this is, or is inside. Nothing in one can change. */
  archive: string | null;
}

/** One kind of file that isn't a design, such as every PDF. */
export interface ClutterKind {
  /** A file extension, or one of a few special names. */
  kind: string;
  group: 'safe' | 'maybeWanted' | 'program' | 'unknown';
  count: number;
  bytes: number;
}

export interface ClutterFile {
  path: string;
  size: number;
}

export interface ClutterProgress {
  folders: number;
  files: number;
  unopened: number;
  /** Folders left alone because a program is installed there. */
  programs: number;
}

export interface ClutterReport {
  /** It was stopped before it had looked everywhere, so nothing is listed. */
  stopped: boolean;
  kinds: ClutterKind[];
  /** The size of the drive, which limits the size of its bin. */
  driveBytes: number | null;
}

export interface CleanReport {
  count: number;
  bytes: number;
  failed: Failure[];
  cancelled: boolean;
  /** What's still there. */
  left: ClutterKind[];
}

export interface ExtractRequest {
  zip: string;
  /** Paths inside the zip file. Empty for everything. */
  chosen: string[];
  folder: string;
  /** Puts everything in a new folder with this name. */
  newFolder: string | null;
  /** Moves the zip file to the bin, if everything was unpacked. */
  deleteZip: boolean;
}

/** What to search for. Anything left out doesn't matter. */
export interface SearchQuery {
  /** Each has to be in the name of the design, or of a folder it's in. */
  words: string;
  minStitches?: number | undefined;
  maxStitches?: number | undefined;
  minColours?: number | undefined;
  maxColours?: number | undefined;
  /** Width and height in millimetres. */
  hoop?: [number, number] | undefined;
}

export interface SearchFound {
  designs: DesignFile[];
  /** Everything looked at so far, whether it matched or not. */
  progress: { designs: number; folders: number; unopened: number };
}

/** What has to match for designs to count as the same. */
export type Sameness = 'colours' | 'stitching' | 'anyType';

export interface DuplicatesReport {
  /** It was stopped before the end, so nothing was compared. */
  stopped: boolean;
  /** Designs that are the same as each other, at least two together. */
  sets: DesignFile[][];
  /** Counts everything, even if there were too many to return. */
  totals: { sets: number; extra: number; extraBytes: number };
}

let lastVisit = 0;

/** Goes up every time, even if the page reloads. */
function nextVisit() {
  lastVisit = Math.max(Date.now(), lastVisit + 1);
  return lastVisit;
}

/** Changes when the file does, so an old picture is never shown. */
function pictureAddress(design: DesignFile, size: 'small' | 'large') {
  const file = convertFileSrc(design.path, 'preview');
  const version = `${design.modified}-${design.size}-${design.colours}`;
  return `${file}?size=${size}&v=${encodeURIComponent(version)}`;
}

/** Everything the interface asks of the app. Failures reject with a message. */
export const api = {
  places: () => invoke<Folder[]>('places'),
  /** Whether a folder can be reached at the moment. */
  isThere: (path: string) => invoke<boolean>('is_there', { path }),
  /** Finds a missing folder on other drives. Each has its drive's name. */
  findElsewhere: (path: string) => invoke<Folder[]>('find_elsewhere', { path }),
  subfolders: (path: string) => invoke<Folder[]>('subfolders', { path }),
  /** Resolves to the paths that have no folders inside. */
  withoutSubfolders: (paths: string[]) =>
    invoke<string[]>('without_subfolders', { paths }),
  /** Designs that aren't known yet are read afterwards, each calling `onRead`. */
  openFolder: (path: string, onRead: (design: DesignRead) => void) =>
    invoke<OpenFolder>('open_folder', {
      path,
      visit: nextVisit(),
      onRead: new Channel(onRead),
    }),
  /** Searches a folder and every folder inside it, until something else is opened. */
  search: (
    path: string,
    query: SearchQuery,
    onFound: (found: SearchFound) => void,
  ) =>
    invoke<{ hasMore: boolean }>('search', {
      path,
      query,
      visit: nextVisit(),
      onFound: new Channel(onFound),
    }),
  /** Compares every design in a folder and the folders inside it. */
  findDuplicates: (
    path: string,
    sameness: Sameness,
    onProgress: (progress: SearchFound['progress']) => void,
  ) =>
    invoke<DuplicatesReport>('find_duplicates', {
      path,
      sameness,
      visit: nextVisit(),
      onProgress: new Channel(onProgress),
    }),
  /** Finds files that aren't designs. */
  findClutter: (
    path: string,
    onProgress: (progress: ClutterProgress) => void,
  ) =>
    invoke<ClutterReport>('find_clutter', {
      path,
      visit: nextVisit(),
      onProgress: new Channel(onProgress),
    }),
  /** The first files of one kind that `findClutter` found. */
  clutterFiles: (kind: string) =>
    invoke<ClutterFile[]>('clutter_files', { kind }),
  /** Moves everything of some kinds to the bin, apart from the paths in `keep`. */
  cleanUp: (kinds: string[], keep: string[]) =>
    invoke<CleanReport>('clean_up', { kinds, keep }),
  /** Which of these files are still where they were. */
  whichExist: (paths: string[]) => invoke<string[]>('which_exist', { paths }),
  /** The search then resolves, with whatever it had found. */
  stopSearch: () => invoke<void>('stop_search', { visit: nextVisit() }),
  /** Reads these designs before the rest of the folder. */
  prioritise: (paths: string[]) => invoke<void>('prioritise', { paths }),
  /** Without `onClash`, nothing happens if any names are already taken. */
  transfer: (
    kind: TransferKind,
    paths: string[],
    folder: string,
    onClash?: OnClash,
  ) =>
    invoke<TransferResult>('transfer', {
      kind,
      paths,
      folder,
      onClash,
    }),
  /** Opens a design in the program that normally opens it. */
  openDesign: (path: string) => invoke<void>('open_design', { path }),
  /** Moves designs and folders to the bin. */
  delete: (paths: string[]) => invoke<DeleteReport>('delete', { paths }),
  /** Moves files made by unzipping or converting to the bin. */
  undoNew: (made: Move[]) => invoke<DeleteReport>('undo_new', { made }),
  /** How the current job is getting on. */
  progress: () => invoke<Progress>('progress'),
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
  convert: (designs: string[], folder: string, onClash?: OnClash) =>
    invoke<TransferResult>('convert', { designs, folder, onClash }),
  /** Unpacks a zip file. Without `onClash`, nothing happens if any names are taken. */
  extract: (request: ExtractRequest, onClash?: OnClash) =>
    invoke<TransferResult>('extract', { request, onClash }),
  /** Removes copies that are still the same as their originals. */
  undoCopy: (copied: Move[]) => invoke<Report>('undo_copy', { copied }),
  /** Resolves to where the new folder is. */
  createFolder: (parent: string, name: string) =>
    invoke<string>('create_folder', { parent, name }),
  /** Designs keep their extension, so `name` shouldn't include it. */
  rename: (path: string, name: string) =>
    invoke<Move>('rename', { path, name }),
  /** Puts files back where they came from, or restores their old names. */
  undoMove: (moved: Move[]) => invoke<Report>('undo_move', { moved }),
  /** The address of a small picture, for the grid. */
  thumbnail: (design: DesignFile) => pictureAddress(design, 'small'),
  /** The address of a large picture, for the details pane. */
  largePicture: (design: DesignFile) => pictureAddress(design, 'large'),
};
